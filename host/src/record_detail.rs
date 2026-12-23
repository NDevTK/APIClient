//! A record's detail as the solver panel shows it: every computed fact of one record store row, in labelled
//! lines of a fixed width the panel pages through. A request record states its egress signals, what an attacker
//! source roots, its minimal input classes, the state it assumed, its params, and each witness with its
//! verification, its steps (poc_steps.rs) and the recipe; an entry point states its act, its listener, the
//! sources the act hands it and each path that reached it with its steps; a finding states its sink, source, the exact payload that fired, a request finding the
//! request that left with its egress signals, its delivery and its steps. Values are the engine's statements, so
//! a JSON text that does not parse is shown as its text, never asserted.

use std::collections::BTreeSet;
use std::sync::Arc;

use apiclient_view::body::{Encoding, LeafKind, NodeValue};
use apiclient_view::endpoint::{Basis, ObservedRequest, ObservedRow, Outcome, Part};
use apiclient_view::surface::{
    AddressRoot, ApiRow, Body, BodyContent, Domain, EntryRow, EntryValue, FindingDelivery,
    FindingRow, InputClass, LeftRequest, ParkedRow, PartKind, Performer, Proof, Provenance,
    RecordClass, Root, Row, SenderPin, UrlAuthority, Verification, Witness,
};

use crate::conditions;
use crate::person_send::Speaker;
use crate::plain_words;
use crate::poc_page::{AttackPage, Look, WITNESS_BYTES};
use crate::poc_steps::{self, Actor};
use crate::record_row::{self, counted};
use crate::registry::serialized_origin;
use crate::request_text::{Input, Mark, RequestText, unnamed_part};
use crate::send_form::LineAct;

/// The advance of the face a label and a value are drawn in, in 2048ths of a CSS pixel: the engine's monospace
/// face (DejaVu Sans Mono, fonts/font_matching.c) advances 1233/2048 em, 6.62 pixels at the detail's 11px. Both
/// cells are drawn in it, so a column count is a width.
const ADVANCE: u32 = 11 * 1233;

/// How many columns a label holds, the label column's CSS width (the first whole pixel past them), and the gap
/// of about one column between a label and its value.
pub const LABEL_COLUMNS: usize = 16;
pub const LABEL_WIDTH: u32 = (LABEL_COLUMNS as u32 * ADVANCE).div_ceil(2048);
pub const LABEL_GAP: u32 = 6;

/// How many columns a value holds in a panel `width` CSS pixels wide: the value column is the panel's width less its 1px left
/// border, a line's two 8px paddings, the label column and its gap, and one column leaves the line's end clear.
pub fn columns_in(width: u32) -> usize {
    let value = width.saturating_sub(1 + 2 * 8 + LABEL_WIDTH + LABEL_GAP);
    (value * 2048 / ADVANCE).saturating_sub(1).max(1) as usize
}

/// One line of a detail: a heading, or a label and a value; a label wider than LABEL_COLUMNS or a value wider
/// than its column continues on the lines below, beside the other cell's continuation or nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailLine {
    pub heading: bool,
    pub label: String,
    pub value: String,
    pub tone: Tone,
    /// What a click on it does.
    pub act: Option<Act>,
}

/// What a click on a detail's line does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// An act on the Send form.
    Form(LineAct),
    /// The engine's own record of what is shown, folded or opened.
    EngineRecord,
    /// Another of an endpoint's requests shown, by its place among them.
    Member(usize),
    /// The guess that a part of the endpoint's path, by its place, is a value split into its values, or put together again.
    Split(usize, bool),
}

/// What a line's colour says beside its words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    /// An attacker chooses it.
    Attacker,
    /// Nothing the run saw says what it is.
    Unknown,
    /// The person can type another value.
    Input,
    /// The person is typing it.
    Editing,
    /// A click changes it.
    Link,
}

/// The columns `c` takes: two for an East Asian wide or fullwidth character, which the engine's CJK fallback
/// draws a full em wide (UAX 11's W and F ranges that face covers), one otherwise.
fn columns(c: char) -> usize {
    match c as u32 {
        0x1100..=0x115F
        | 0x2E80..=0x303E
        | 0x3041..=0x33FF
        | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF
        | 0xA000..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE4F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

/// `s` broken into lines of at most `width` columns, as a table cell wraps: after the line's last space when the
/// rest of the line fits on the next, else at the column. A space past the column hangs, unseen, at the line's
/// end, and a character wider than `width` stands alone. Every character is kept, so the lines join back into `s`.
fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut used = 0;
    // Where the current line may break: the byte offset after its last space, and the columns before it.
    let mut after_space: Option<(usize, usize)> = None;
    for c in s.chars() {
        let w = columns(c);
        let line = lines.last_mut().expect("one line stands");
        if c != ' ' && used + w > width && !line.is_empty() {
            let tail = match after_space {
                Some((at, before)) if at < line.len() && used - before + w <= width => {
                    used -= before;
                    line.split_off(at)
                }
                _ => {
                    used = 0;
                    String::new()
                }
            };
            lines.push(tail);
            after_space = None;
        }
        let line = lines.last_mut().expect("one line stands");
        line.push(c);
        used += w;
        if c == ' ' {
            after_space = Some((line.len(), used));
        }
    }
    lines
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

/// The detail being built, whose values take so many columns.
pub struct Lines(pub Vec<DetailLine>, usize);

impl Lines {
    pub fn new(columns: usize) -> Lines {
        Lines(Vec::new(), columns)
    }

    pub fn heading(&mut self, h: &str) {
        self.0.push(DetailLine {
            heading: true,
            label: h.to_owned(),
            value: String::new(),
            tone: Tone::Plain,
            act: None,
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
            l[k].label = if opened {
                "\u{25be} Engine record, for debugging".to_owned()
            } else {
                let n = l.len() - k - 1;
                l.truncate(k + 1);
                format!("\u{25b8} Engine record, for debugging: {n} lines")
            };
        }
        l
    }

    /// `label` and `value`, each escaped and wrapped in its own column, side by side: the field takes the lines
    /// of the taller cell, and the other continues with empty lines.
    pub fn field(&mut self, label: &str, value: &str) {
        self.toned(label, &escaped(value), Tone::Plain);
    }

    /// The same with `value` in a format that has its own escapes, whose control characters alone are escaped.
    fn toned(&mut self, label: &str, value: &str, tone: Tone) {
        self.acting(label, value, tone, None);
    }

    /// The same, each of whose lines does `act` when it is clicked.
    pub fn acting(&mut self, label: &str, value: &str, tone: Tone, act: Option<LineAct>) {
        let value: String = value
            .chars()
            .map(|c| match c {
                c if c.is_control() => c.escape_debug().to_string(),
                c => c.to_string(),
            })
            .collect();
        let mut labels = wrap(&escaped(label), LABEL_COLUMNS);
        let mut values = wrap(&value, self.1);
        let n = labels.len().max(values.len());
        labels.resize(n, String::new());
        values.resize(n, String::new());
        for (label, value) in labels.into_iter().zip(values) {
            self.0.push(DetailLine {
                heading: false,
                label,
                value,
                tone,
                act: act.map(Act::Form),
            });
        }
    }

    /// `label` and `value`, each of whose lines does `act` when it is clicked.
    pub fn link(&mut self, label: &str, value: &str, act: Act) {
        let from = self.0.len();
        self.toned(label, value, Tone::Link);
        for l in &mut self.0[from..] {
            l.act = Some(act);
        }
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
        RecordClass::SecurityApi => "security-relevant API record",
        RecordClass::RequestFinding => "request-class finding",
        RecordClass::SinkFinding => "sink finding",
    }
}

/// A PoC's or a witness's steps (poc_steps.rs) from its `acts` and its `attack`, one numbered line each naming
/// who performs it; texts outside their grammar are shown as the engine wrote them.
fn steps(l: &mut Lines, acts: Option<&str>, attack: Option<&str>) {
    match poc_steps::steps(acts, attack) {
        Some(steps) => {
            if steps.is_empty() {
                l.field("steps", "none: the page reaches it on its own");
            }
            for (k, s) in steps.iter().enumerate() {
                let who = match s.actor {
                    Actor::Person => "you",
                    Actor::Attacker => "attacker",
                };
                l.field(&format!("{} {who}", k + 1), &s.text);
            }
        }
        None => {
            l.opt("acts", &acts.map(str::to_owned));
            l.opt("attack", &attack.map(str::to_owned));
        }
    }
}

/// endpoint.h's `witnessClass` (ENDPOINT_WITNESS_CLASSES) by what it answers: whether the address may rest on a
/// value the engine pinned on the sighting's path rather than bytes a server sent. It is not the sighting's
/// verification, which each Sighting states. A word outside the list is shown as the engine wrote it.
fn pinned_value(word: &str) -> &str {
    match word {
        "unasked" => "not asked: no flow stood when the address was recorded",
        "no-witness" => "none: the path pinned no source's value",
        "may-rest-on" => "the address may rest on a value the engine pinned",
        w => w,
    }
}

/// The URL-authority signal: the marker found, or unknown.
fn authority(u: &UrlAuthority) -> &str {
    match u {
        UrlAuthority::Found(m) => m,
        UrlAuthority::Unknown => "unknown",
    }
}

/// A request finding's request that left, and the egress signals the zone computed from it: the destination as
/// the egress policy's signal beside Fetch's word, which may be the empty string.
fn left_request(l: &mut Lines, r: &LeftRequest) {
    l.heading("Request that left");
    l.field("method", &r.method);
    l.field("address", &r.url);
    l.field("address class", &r.address_class);
    l.heading("Egress signals");
    l.field(
        "destination",
        &format!(
            "{} (Fetch destination \"{}\")",
            r.destination_signal, r.destination
        ),
    );
    l.field("credentials", &r.credentials);
    l.field("URL authority", authority(&r.url_authority));
}

/// A recipe in hex, as its digest and size.
fn recipe(l: &mut Lines, digest: &str, hex: &str) {
    l.field(
        "recipe",
        &format!("sha256 {digest}, {} bytes", hex.len() / 2),
    );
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
        l.toned("", "an attacker can choose it", tone);
    }
    if let Some(e) = &i.example {
        l.field("  example", e);
    }
    for limit in limits(&i.domain) {
        l.field("  must be", &limit);
    }
    for o in &i.others {
        l.field("  also sent", o);
    }
}

/// The request, under `title`, as one a person can send, each value marked with how it is known, and what it takes from elsewhere.
fn request(l: &mut Lines, title: &str, r: &RequestText, body: Option<Encoding>) {
    l.heading(title);
    l.toned(&r.method, &r.address, Tone::Plain);
    for (name, value, mark) in &r.headers {
        let (label, tone) = match mark {
            Mark::Unknown => (mark.word(), Tone::Unknown),
            m if *m == r.known() => ("", Tone::Plain),
            m => (m.word(), Tone::Plain),
        };
        l.toned(label, &format!("{name}: {value}"), tone);
    }
    for from in &r.nameless {
        l.field("", &format!("and a header whose name is {from}"));
    }
    let marked = |l: &mut Lines, mark: Option<Mark>, text: &str| {
        let tone = if mark == Some(Mark::Unknown) {
            Tone::Unknown
        } else {
            Tone::Plain
        };
        l.toned(mark.map_or("", Mark::word), text, tone);
    };
    if !r.body_lines.is_empty() {
        l.heading(match body {
            Some(Encoding::Json) => "Body, JSON",
            Some(Encoding::Form) => "Body, form fields",
            Some(Encoding::Multipart) => "Body, multipart form",
            Some(Encoding::Text) => "Body, text",
            Some(Encoding::Protobuf) => "Body, Protocol Buffers message",
            Some(Encoding::Grpc | Encoding::GrpcText) => "Body, gRPC messages",
            Some(Encoding::Bytes) | None => "Body, bytes",
        });
        for line in &r.body_lines {
            marked(l, line.mark, &line.text);
        }
    }
    if !r.address_values.is_empty() {
        l.heading("Values in the address");
        for (name, value, mark) in &r.address_values {
            marked(l, Some(*mark), &format!("{name} = {value}"));
        }
    }
    if !r.inputs.is_empty() {
        l.heading("Where values come from");
        for i in &r.inputs {
            input_value(l, i);
        }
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
        Outcome::Answered {
            status,
            from_cache,
            mime,
        } => {
            l.field("status", &status.to_string());
            if !mime.is_empty() {
                l.field("type", mime);
            }
            if *from_cache {
                l.field("from", "the browser's cache");
            }
        }
        Outcome::NetworkError(why) => l.field("no answer", why),
        Outcome::Declined(why) => l.field("not sent", why),
    }
}

/// The values a request carried before the ones it last did, under the names they stood at.
fn earlier_values(l: &mut Lines, o: &ObservedRequest) {
    let params = o.params.iter().map(|p| {
        let earlier = p.examples.iter().skip(1).map(|e| e.text.as_str());
        (p.name.as_str(), earlier.collect::<Vec<_>>())
    });
    let nodes = match o.body.as_ref().map(|b| &b.content) {
        Some(BodyContent::Composed(c)) => &c.nodes[..],
        _ => &[],
    };
    let leaves = nodes.iter().filter_map(|n| match &n.value {
        NodeValue::Leaf(leaf) => Some((
            n.name.as_ref().map_or("an item", |m| m.text.as_str()),
            leaf.others.iter().map(String::as_str).collect(),
        )),
        _ => None,
    });
    let held: Vec<(&str, Vec<&str>)> = params
        .chain(leaves)
        .filter(|(_, earlier)| !earlier.is_empty())
        .collect();
    if held.is_empty() {
        return;
    }
    l.heading("Earlier values");
    for (name, earlier) in held {
        for (k, value) in earlier.into_iter().enumerate() {
            l.field(if k == 0 { name } else { "" }, value);
        }
    }
}

/// What the person's page sent to an endpoint: each request that carries other names, as it was last sent, and what
/// came back for it.
fn observed(l: &mut Lines, row: &ObservedRow) {
    for (k, o) in row.requests.iter().enumerate() {
        let title = match (row.requests.len(), k) {
            (1, _) => "Request".to_owned(),
            (n, 0) => format!("Request 1 of {n}, which Copy and Send take"),
            (n, k) => format!("Request {} of {n}", k + 1),
        };
        request(
            l,
            &title,
            &RequestText::observed(&row.key.method, o),
            encoding(o.body.as_ref()),
        );
        if o.beside > 0 {
            let others = counted(o.beside as u64, "other request");
            l.field(
                "batch",
                &format!("the page sent it together with {others}; here it is alone"),
            );
        }
        earlier_values(l, o);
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

/// What an attacker decides of the request, and what it takes for the page to send it.
fn reach(l: &mut Lines, a: &ApiRow) {
    if let Some(can) = record_row::attacker_part(a) {
        l.heading("What an attacker can do");
        l.toned("", &can, Tone::Attacker);
        if !a.safe_method {
            let said = format!("{} may change something on the server", a.method);
            l.field("method", &said);
        }
    }
    // Those of a part no run has shown they bring about are the solver's own business.
    let triggers = a.part.triggers.iter();
    let triggers = triggers.filter(|_| a.part.part == PartKind::Triggered);
    for (way, d) in triggers.enumerate() {
        for (k, takes) in plain_words::trigger(d, &a.partition).iter().enumerate() {
            let label = match (way, k) {
                (0, 0) => "takes",
                (_, 0) => "or takes",
                _ => "and",
            };
            l.field(label, takes);
        }
    }
    if let Some(r) = &a.attacker {
        let words = |root: &str| plain_words::source(root, &a.partition);
        if let Some(root) = &r.address {
            l.toned("address", &words(root), Tone::Attacker);
        }
        for (name, root) in &r.headers {
            l.toned(&format!("header {name}"), &words(root), Tone::Attacker);
        }
        // Sources the engine keeps apart, as each message a path takes, read alike are said once.
        for said in r.body.iter().map(|x| words(x)).collect::<BTreeSet<_>>() {
            l.toned("body", &said, Tone::Attacker);
        }
        l.field(
            "victim",
            if r.victim_act {
                "has to act on the page"
            } else {
                "only has to open the page"
            },
        );
    }
    l.heading("When the page sends it");
    l.field("found", plain_words::provenance(a.provenance));
    if a.driven {
        l.field("", "in code this visit did not run");
    }
    let shown = a.simplest();
    let checks = shown.map_or_else(Vec::new, |w| w.assumed.assumed());
    let own = checks.iter().map(|x| conditions::of(x, &a.partition));
    let (needs, inside) = conditions::said(own.collect());
    for x in &needs {
        l.field("needs", x);
    }
    // Each set of states is one way there; a way a new visitor has is no need.
    let mut or = false;
    for set in a.assumes.iter().flatten() {
        let states = set.priced();
        let states = states.iter().map(|x| conditions::of_state(x, &a.partition));
        let (mut ways, _) = conditions::said(states.collect());
        ways.retain(|w| !needs.contains(w));
        for (i, x) in ways.iter().enumerate() {
            let label = match (i, or) {
                (0, false) => "needs",
                (0, true) => "or needs",
                _ => "and",
            };
            l.field(label, x);
        }
        or |= !ways.is_empty();
    }
    if inside > 0 {
        let n = counted(inside as u64, "choice");
        let what = format!("{n} inside the code it runs, listed in the engine record");
        l.field("and", &what);
    }
    let reachable = record_row::attacker_part(a).is_some();
    if reachable {
        let inputs = a.input_class.iter().flatten().map(|i| {
            let from = plain_words::source(&i.source, &a.partition);
            format!("{from}: {}", plain_words::input(i.class))
        });
        for said in inputs.collect::<BTreeSet<_>>() {
            l.field("input", &said);
        }
    }
    let shown = if reachable { attacked(a) } else { shown };
    if let Some(w) = shown
        && let Some(acts) = w.acts.as_deref()
    {
        l.heading("Steps");
        steps(l, Some(acts), attack_of(w));
    }
}

fn api(l: &mut Lines, a: &ApiRow) {
    request(
        l,
        "Request",
        &RequestText::new(a),
        encoding(a.body.as_ref()),
    );
    if a.operations_by_example {
        l.heading("Operation");
        let of = a.operations.iter().map(record_row::operation);
        let of: Vec<String> = of.collect();
        l.field("named", &format!("{}, by the example body", of.join(", ")));
        l.field("", "the page's code decides it as it runs");
    }
    reach(l, a);
    engine_record(l, a);
}

/// The record as the engine states it, for a person who follows it into the engine.
fn engine_record(l: &mut Lines, a: &ApiRow) {
    l.engine_record();
    l.field("class", class_name(a.class));
    l.field("address", &a.address);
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
    l.field("driven", if a.driven { "yes" } else { "no" });
    l.field("door", &a.door);
    l.field("address class", &a.address_class);
    l.field("pinned value", pinned_value(&a.witness_class));
    l.field(
        "address root",
        &match &a.address_root {
            AddressRoot::Concrete => "concrete".to_owned(),
            AddressRoot::Unrooted => "no source".to_owned(),
            AddressRoot::Sources(s) => s.clone(),
        },
    );
    l.field("same-origin test", &a.destinations.join(", "));
    // Which of the address's bytes each source supplied, where some did: a concrete address is one literal span.
    if a.address_spans.iter().any(|x| x.root != Root::Literal) {
        l.heading("Address bytes");
        for x in &a.address_spans {
            let (label, from) = match &x.root {
                Root::Literal => ("the page's", None),
                Root::Attacker(r) => ("attacker's", Some(r.as_str())),
                Root::Other(r) => ("other source's", Some(r.as_str())),
                Root::Unsourced => ("unsourced", None),
            };
            match from {
                Some(r) => l.field(label, &format!("{} from {r}", x.text)),
                None => l.field(label, &x.text),
            }
        }
    }
    l.heading("Egress signals");
    for c in &a.credentials {
        l.field("credentials", c.as_deref().unwrap_or("unstated"));
    }
    l.field("URL authority", authority(&a.url_authority));
    if let Some(r) = &a.attacker {
        l.heading("Attacker roots");
        l.opt("address", &r.address);
        for (name, root) in &r.headers {
            l.field(&format!("header {name}"), root);
        }
        for root in &r.body {
            l.field("body", root);
        }
        l.field(
            "victim act",
            if r.victim_act { "needed" } else { "not needed" },
        );
    }
    if let Some(n) = &a.needs {
        l.heading("Delivery");
        l.field(
            "address only",
            if n.common {
                "some sighting"
            } else {
                "no sighting"
            },
        );
        for (k, d) in n.deliveries.iter().enumerate() {
            let act = if d.victim_act {
                "with a victim act"
            } else {
                "with no victim act"
            };
            l.field(
                &format!("delivery {}", k + 1),
                &format!("{act}: {}", d.sources),
            );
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
    if let Some(sets) = &a.assumes {
        l.heading("Assumed state");
        for (k, set) in sets.iter().enumerate() {
            let v: Vec<String> = set
                .priced()
                .iter()
                .map(|x| format!("{} {}", x.kind, x.name))
                .collect();
            let v = if v.is_empty() {
                "nothing: observed state".to_owned()
            } else {
                v.join(", ")
            };
            l.field(&format!("way {}", k + 1), &v);
        }
    }
    l.heading("Sightings");
    l.field(
        "seen",
        &format!("at least {}", counted(a.sightings, "time")),
    );
    l.field("listed", "those that need the least");
    for (k, w) in a.witnesses.values().enumerate() {
        l.heading(&format!("Sighting {}", k + 1));
        let Some(w) = w else {
            l.field("verification", "no flow stood at the sighting");
            continue;
        };
        l.field(
            "verification",
            match w.verification {
                Verification::Verified => "fire-verified",
                Verification::Candidate => "a candidate, not fired",
                Verification::NoCandidate => "no candidate",
            },
        );
        l.field("world", &format!("{} at work {}", w.world, w.work));
        let attack = match &w.proof {
            Some(Proof::Proven { attack, .. }) => Some(attack.as_str()),
            _ => None,
        };
        match &w.acts {
            Some(j) => steps(l, Some(j), attack),
            None => l.field("steps", "a called member has no act a person performs"),
        }
        for x in &w.assumed.assumed() {
            l.field("assumed", &plain_words::assumed(x, &a.partition));
        }
        match &w.proof {
            None => {}
            Some(Proof::Proven {
                recipe_digest,
                recipe: r,
                ..
            }) => recipe(l, recipe_digest, r),
            Some(Proof::Refused(why)) => l.field("not a PoC", why),
        }
    }
}

/// What an event someone else can cause is, as one sentence.
pub fn entry_sentence(e: &EntryRow) -> String {
    if e.act == e.event_type {
        format!("on {}", e.target)
    } else {
        format!("{} on {}", e.event_type, e.target)
    }
}

fn entry(l: &mut Lines, e: &EntryRow) {
    if e.reached {
        l.heading("What someone else can do");
        l.toned(
            &e.act,
            &entry_sentence(e),
            match e.by {
                Performer::Attacker => Tone::Attacker,
                Performer::Victim => Tone::Plain,
            },
        );
        l.field(
            "who",
            match e.by {
                Performer::Attacker => "another page can do it by itself",
                Performer::Victim => "a person using the page, whom an attacker gets to do it",
            },
        );
    } else {
        l.heading("Not attacker reachable");
        l.field(&e.act, &entry_sentence(e));
        l.field(
            "needs",
            "the page to do something it did not do on this visit",
        );
    }
    for s in &e.sources {
        let v = match &s.value {
            EntryValue::Js(types) => types.join(" or "),
            EntryValue::Bytes => "text".to_owned(),
        };
        let from = plain_words::source(&s.name, &e.partition);
        l.field("hands it", &format!("{from}: {v}"));
    }
    // Each path that reached it: the acts that reached it as steps, and the class it held of each source.
    let n = e.paths.len();
    for (k, path) in e.paths.iter().enumerate() {
        l.heading(&if n == 1 {
            "Steps".to_owned()
        } else {
            format!("Steps, way {}", k + 1)
        });
        match &path.acts {
            Some(acts) => steps(l, Some(acts), None),
            None => l.field("steps", "a called member has no act a person performs"),
        }
        for (s, c) in e.sources.iter().zip(&path.classes) {
            let from = plain_words::source(&s.name, &e.partition);
            l.field("needs", &format!("{from}: {}", plain_words::input(*c)));
        }
        l.opt("not composed", &path.compose_refused);
    }
    l.engine_record();
    l.field("class", class_name(e.class));
    l.opt("handler", &e.handler);
    l.field("listener", &e.listener);
    l.field("origin", &e.origin);
    l.field("identity", &e.identity.to_string());
    l.opt("route", &e.route);
    l.opt("route refused", &e.route_refused);
}

/// `row`'s title.
pub fn title(row: &Row) -> String {
    match row {
        Row::Api(a) => {
            let r = RequestText::new(a);
            let own = r.template.strip_prefix(&a.partition);
            format!("{} {}", r.method, own.unwrap_or(&r.template))
        }
        Row::Entry(e) => format!("{} {}", e.act, entry_sentence(e)),
        Row::Finding(f) => finding_title(f),
        Row::Parked(p) if record_row::only_forced(p) => {
            format!("Input reaches {}, not attacker reachable", p.search.sink)
        }
        Row::Parked(p) => format!("Input reaches {}, not proven", p.search.sink),
        Row::Observed(o) => format!("{} {}", o.key.method, observed_address(o)),
        Row::Gap(_) | Row::Group(_) | Row::Refused(_) => {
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
                let sent = sent.filter(|p| p.location == "path" && p.name == *name);
                let values: BTreeSet<&str> = sent
                    .flat_map(|p| p.examples.iter().map(|e| e.text.as_str()))
                    .collect();
                match (values.first(), values.len()) {
                    (Some(one), 1) => address.push_str(one),
                    _ => {
                        let after = name.strip_suffix(" id").unwrap_or(name);
                        address.push_str(&format!("{before}<{}>{behind}", unnamed_part(after)));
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
        format!("The attacker's script runs, by {}", f.sink)
    }
}

/// The parts of an endpoint's path that were taken for values by their looks, each with the values seen there and a click
/// that lists them one by one, and the ones the person split, with the click that puts them together.
pub fn guesses(row: &Row, columns: usize) -> Vec<DetailLine> {
    let (key, split, params) = match row {
        Row::Group(g) => (&g.key, &g.split, &g.params[..]),
        Row::Observed(o) => (&o.key, &o.split, &[][..]),
        _ => return Vec::new(),
    };
    let mut l = Lines::new(columns);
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

/// What a finding is, as one sentence.
pub fn finding_sentence(f: &FindingRow) -> String {
    let from = plain_words::entrance(&f.source, &f.partition);
    if f.request.is_some() {
        format!("A request goes where the attacker says, from {from}")
    } else {
        format!("The attacker's script runs, from {from}")
    }
}

/// What a search that proved nothing is about, as one sentence.
pub fn parked_sentence(p: &ParkedRow) -> String {
    let from = plain_words::entrance(&p.search.source, &p.partition);
    match p.class {
        RecordClass::RequestFinding => format!("A request's address may come from {from}"),
        _ => format!("{} takes text from {from}", p.search.sink),
    }
}

/// The messages one path needs together, by the origin each sender must have. An origin compared after a computation is
/// named with what was compared, since the sender's own may be spelled otherwise.
pub fn senders(together: &[SenderPin]) -> String {
    let one = |p: &SenderPin| match &p.subject {
        Some(s) if *s == p.principal => p.equals.clone(),
        Some(s) => format!("a sender whose {s} is {}", p.equals),
        None => format!(
            "a sender for whom a value computed from {} is {}",
            p.principal, p.equals
        ),
    };
    let v: Vec<String> = together.iter().map(one).collect();
    match &v[..] {
        [one] => format!("a message from {one}"),
        all => format!("messages from {}", all.join(" and ")),
    }
}

/// A search that proved nothing as a person reads how far it got while the solver `works`, or once it does not; the engine's own
/// words are last.
fn parked(l: &mut Lines, p: &ParkedRow, works: bool) {
    let forced = record_row::only_forced(p);
    if forced {
        l.heading("Not attacker reachable");
        l.field("", &parked_sentence(p));
    } else {
        l.heading("Reached, not proven");
        l.toned("", &parked_sentence(p), Tone::Attacker);
        if record_row::forced_on(p).is_none() {
            l.field(
                "means",
                "input an attacker chooses gets this far and no payload has run yet; that does not make it safe",
            );
        }
    }
    for (k, need) in record_row::forced_on(p).iter().flatten().enumerate() {
        l.field(if k == 0 { "needs" } else { "and" }, need);
    }
    if record_row::forced_on(p).is_some() {
        l.field(
            "means",
            if forced {
                "a payload ran only with that in place, which an attacker's page cannot bring about"
            } else {
                "input an attacker chooses gets this far; a payload ran with that in place, and a way to it without that is not ruled out"
            },
        );
    }
    let n = p.searches.len();
    for (k, s) in p.searches.iter().enumerate() {
        l.heading(&if n == 1 {
            "What was tried".to_owned()
        } else {
            format!("What run {} of {n} tried", k + 1)
        });
        l.field("payloads", &s.tried.to_string());
        l.field(
            "arrived",
            &format!("{} got to {}", s.reached, p.search.sink),
        );
        l.field(
            "state",
            if s.over {
                "nothing left to try"
            } else {
                plain_words::open_search(works)
            },
        );
        let why = plain_words::stopped_search(s, &p.search.sink);
        l.opt("stopped by", &why);
        for (k, together) in s.sender_demand.iter().enumerate() {
            l.field(if k == 0 { "needs" } else { "or" }, &senders(together));
        }
        for b in &s.policy_blocks {
            l.heading("Blocked by the page's policy");
            l.field("directive", &b.directive);
            l.field("policy", &b.policy);
            l.field("payload", &b.poc);
            l.field(
                "means",
                "the payload got there and this directive refused to run it",
            );
        }
        l.opt("only where", &s.delivery.precondition);
        transform(l, &s.delivery);
    }
    l.engine_record();
    l.field("sink", &p.search.sink);
    l.field("source", &p.search.source);
    l.field("origin", &p.partition);
    for s in &p.searches {
        delivery(l, &s.delivery);
    }
}

/// A finding as a person proves and repeats it: what it is, the address that proves it, who does what, and the way
/// from the attacker's input to the sink. The engine's own record of it is last.
fn finding(l: &mut Lines, f: &FindingRow, run: Option<ProofRun>) {
    l.heading("Proven");
    l.toned("", &finding_sentence(f), Tone::Attacker);
    l.opt("not asked", &plain_words::not_asked(&f.not_asked));
    l.field(
        "how",
        "the solver delivered this payload, and it ran in this browser",
    );
    if let Some((said, tone)) = run.map(proof_run) {
        l.toned("in your page", said, tone);
    }
    l.toned("payload", &f.poc, Tone::Plain);
    l.heading("Steps");
    steps(l, f.acts.as_deref(), Some(&f.attack));
    l.heading("From the attacker to the sink");
    let words = |s: &str| plain_words::source(s, &f.partition);
    l.toned("input", &words(&f.source), Tone::Attacker);
    l.field("sink", &f.sink);
    l.field("  runs on", &f.fires_on);
    // What the page checks of an attacker's input, whose value the steps hold.
    let checked = f.input_class.iter().filter(|i| i.class != InputClass::Any);
    for said in checked.map(|i| words(&i.source)).collect::<BTreeSet<_>>() {
        l.field(
            "  checked",
            &format!("{said}: the page checks it, so keep it as the steps have it"),
        );
    }
    if let Some(r) = &f.request {
        left_request(l, r);
    }
    transform(l, &f.delivery);
    l.engine_record();
    l.field("class", class_name(f.class));
    l.field("source", &f.source);
    l.field("origin", &f.partition);
    l.field("identity", &f.identity.to_string());
    l.field("search", &format!("{} document re-runs", f.searched));
    if let Some(n) = f.delivery_probed {
        l.field("delivery probe", &format!("reached the sink in {n} runs"));
    }
    l.opt("pinned sources", &f.pinned_sources);
    delivery(l, &f.delivery);
    recipe(l, &f.recipe_digest, &f.recipe);
}

/// A set of bytes solve.c states as their characters (`sourceEncodes`, the bytes the source's transform encodes,
/// and `sourceDelivers`, those a run saw arrive), one by one with the space named, and the empty set as such.
fn byte_set(s: &str) -> String {
    if s.is_empty() {
        return "no byte".to_owned();
    }
    s.chars()
        .map(|c| match c {
            ' ' => "space".to_owned(),
            c => c.to_string(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The bytes the browser encodes in the source, and those a run saw reach the sink.
fn transform(l: &mut Lines, d: &FindingDelivery) {
    // The browser's encoding of the source and what a run saw reach the sink are two facts: a page that decodes the
    // source hands the sink the characters the browser had encoded.
    l.opt(
        "browser encodes",
        &d.source_encodes.as_deref().map(byte_set),
    );
    l.opt(
        "sink receives",
        &d.source_delivers.as_deref().map(|s| {
            let decoded = d
                .source_encodes
                .as_deref()
                .is_some_and(|e| s.chars().any(|c| e.contains(c)));
            let by = if decoded {
                ", which the page decodes"
            } else {
                ""
            };
            format!("{}{by}", byte_set(s))
        }),
    );
}

/// The source's declared delivery a finding or a parked search states, under its heading.
fn delivery(l: &mut Lines, d: &FindingDelivery) {
    l.heading("Delivery");
    l.opt("kind", &d.kind);
    l.opt("prefix", &d.prefix);
    l.opt("key", &d.key);
    if let Some(r) = &d.message_routes {
        l.field("message routes", &r.join(", "));
    }
    l.opt("attacker policy", &d.attacker_policy);
    l.opt("precondition", &d.precondition);
    l.opt("principal", &d.principal_demand);
    l.opt("principal pins", &d.principal_pins);
    l.opt("origin candidates", &d.origin_candidates);
}

/// A form a record's request can be copied in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyForm {
    Address,
    Curl,
    Fetch,
    Http,
    /// A proof or an entry point as the page an attacker hosts (poc_page.rs).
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

/// The address of an attack (solver/attack.h) whose one step is to open it, under no name and from no page of the
/// attacker's.
fn opened_address(attack: &str) -> Option<String> {
    let steps: serde_json::Value = serde_json::from_str(attack).ok()?;
    let [step] = steps.as_array()?.as_slice() else {
        return None;
    };
    let bare = step.get("name").is_none() && step.get("referrer").is_none();
    (step.get("step")?.as_str()? == "open" && bare)
        .then(|| step.get("address")?.as_str().map(str::to_owned))
        .flatten()
}

/// The address whose opening is all of the proof `f`: no act follows it.
pub fn proof_address(f: &FindingRow) -> Option<String> {
    f.acts.is_none().then(|| opened_address(&f.attack))?
}

/// The marker a proof's witness posts (solver/solve.h's SOLVE_WITNESS_MARKER_DIGITS), as `poc` states it.
pub fn proof_marker(poc: &str) -> Option<&str> {
    let (_, rest) = poc.split_once("postMessage(")?;
    let (marker, _) = rest.split_once(',')?;
    let digits = marker.len() == 15 && marker.bytes().all(|b| b.is_ascii_digit());
    (digits && !marker.starts_with('0')).then_some(marker)
}

/// What became of a proof the person opened in their page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProofRun {
    Opening,
    Ran,
    /// The page's load ended and it has not run.
    NotRun,
    /// No page of that address was shown, or its process ended.
    NoPage,
}

/// `run` as the finding's detail says it, with its tone.
pub fn proof_run(run: ProofRun) -> (&'static str, Tone) {
    match run {
        ProofRun::Opening => ("opening it", Tone::Plain),
        ProofRun::Ran => ("it ran in your page", Tone::Attacker),
        ProofRun::NotRun => (
            "not on this visit. It ran on the solver's visit, so the proof stands; the page can answer another visit differently",
            Tone::Plain,
        ),
        ProofRun::NoPage => ("the page did not load", Tone::Plain),
    }
}

/// The witness whose steps show what an attacker does with `a`: one a run verified, or else the one with the fewest, of
/// those whose path assumed nothing.
fn attacked(a: &ApiRow) -> Option<&Witness> {
    let proven = |w: &Witness| matches!(w.proof, Some(Proof::Proven { .. }));
    let all = a.witnesses.values().flatten().map(Arc::as_ref);
    all.filter(|w| w.acts.is_some() && w.assumed.is_empty())
        .min_by_key(|w| (!proven(w), w.relies))
}

/// The attack a run verified `w` by.
fn attack_of(w: &Witness) -> Option<&str> {
    match &w.proof {
        Some(Proof::Proven { attack, .. }) => Some(attack),
        _ => None,
    }
}

/// The request `a` as what to look for once its steps are done: what an attacker chooses of it, whether it takes the
/// person's cookies along, and what no run has shown. `attack` is what a verifying run delivered.
fn request_to_look_for(a: &ApiRow, attack: Option<&str>) -> String {
    let r = RequestText::new(a);
    let words = |root: &str| plain_words::source(root, &a.partition);
    let mut said = format!(
        "Look for the request {} {} from the target's page.",
        r.method, r.address
    );
    let mut chosen: BTreeSet<String> = r
        .inputs
        .iter()
        .filter(|i| i.attacker)
        .map(|i| format!("<{}>, from {}", i.name, i.from))
        .collect();
    if let Some(roots) = a.attacker.as_ref().filter(|_| chosen.is_empty()) {
        let part = |what: String, root: &str| format!("{what}, from {}", words(root));
        let address = roots.address.iter();
        chosen.extend(address.map(|x| part("a part of its address".to_owned(), x)));
        let headers = roots.headers.iter();
        chosen.extend(headers.map(|(n, x)| part(format!("its header {n}"), x)));
        let body = roots.body.iter();
        chosen.extend(body.map(|x| part("a part of its body".to_owned(), x)));
    }
    let chosen: Vec<String> = chosen.into_iter().collect();
    said.push_str(&if chosen.is_empty() {
        " Your page makes the target's page send it, and you choose no part of it.".to_owned()
    } else {
        format!(" What you choose of it: {}.", chosen.join("; and "))
    });
    if !a.safe_method {
        let method = &a.method;
        said.push_str(&format!(" {method} may change something on the server."));
    }
    if attack.is_some_and(|x| x.contains(WITNESS_BYTES)) {
        said.push_str(&format!(
            " The steps carry {WITNESS_BYTES} in that place: put your own text there."
        ));
    }
    let own = a.destinations.iter().all(|d| d == "same-origin") && !a.destinations.is_empty();
    let mode = |m: &str| {
        !a.credentials.is_empty() && a.credentials.iter().all(|c| c.as_deref() == Some(m))
    };
    said.push_str(if mode("include") || (mode("same-origin") && own) {
        " It takes the person's cookies along."
    } else if mode("omit") {
        " It takes no cookies along."
    } else {
        " Whether it takes cookies along is not known."
    });
    said.push_str(" The solver saw it leave the page's code and did not send it: what the server does with it is not proven.");
    said
}

/// The attacker's page that performs `row`'s steps (poc_page.rs): a finding's, as they fired; those of a request an
/// attacker chooses a part of or makes the page send, by the witness that stands best; and an entry point's an attacker
/// reaches, which nothing fired. Its page is the one of the record's origin among `speakers`. None for a record no
/// attacker's page reaches, and for a parked search.
fn attack_page(row: &Row, speakers: &[Speaker]) -> Option<String> {
    let page = |origin: &str| {
        speakers
            .iter()
            .map(|s| &s.record)
            .find(|r| serialized_origin(&r.origin) == origin)
            .map(|r| r.url.as_str())
    };
    match row {
        Row::Finding(f) => AttackPage {
            acts: f.acts.as_deref(),
            attack: Some(&f.attack),
            page: &f.partition,
            origin: &f.partition,
            policy: f.delivery.attacker_policy.as_deref(),
            unfired: None,
            not_asked: plain_words::not_asked(&f.not_asked),
            look: match (&f.request, proof_marker(&f.poc)) {
                (Some(r), _) => Look::Request(format!(
                    "Look for the request {} {} from the target's page. Your server gets it, and nothing tells this page.",
                    r.method, r.url
                )),
                (None, Some(m)) => Look::Marker(m),
                (None, None) => Look::Unseen,
            },
        }
        .page(),
        Row::Api(a) => {
            record_row::attacker_part(a)?;
            let w = attacked(a)?;
            let attack = attack_of(w);
            let unfired = match &w.proof {
                Some(Proof::Proven { .. }) => None,
                Some(Proof::Refused(why)) => Some(plain_words::no_proof(why)),
                None => Some(plain_words::no_proof("candidate")),
            };
            AttackPage {
                acts: Some(w.acts.as_deref()?),
                attack,
                page: page(&a.partition).unwrap_or(&a.partition),
                origin: &a.partition,
                policy: None,
                unfired,
                not_asked: None,
                look: Look::Request(request_to_look_for(a, attack)),
            }
            .page()
        }
        Row::Entry(e) if e.reached => AttackPage {
            acts: Some(e.paths.iter().find_map(|p| p.acts.as_deref())?),
            attack: None,
            page: page(&e.origin)?,
            origin: &e.origin,
            policy: None,
            unfired: Some(plain_words::no_proof("entry-point")),
            not_asked: None,
            look: Look::Unseen,
        }
        .page(),
        _ => None,
    }
}

/// `row`'s request in `form`, or None where it has none in it; `speakers` are the documents of the person's page.
pub fn copy(row: &Row, form: CopyForm, speakers: &[Speaker]) -> Option<String> {
    if form == CopyForm::Page {
        return attack_page(row, speakers);
    }
    let r = match row {
        Row::Api(a) => RequestText::new(a),
        Row::Observed(o) => RequestText::observed(&o.key.method, o.requests.first()?),
        // The address the attacker's one act opens; a proof with other acts is no address.
        Row::Finding(f) if form == CopyForm::Address => return proof_address(f),
        _ => return None,
    };
    match form {
        CopyForm::Address => Some(r.address),
        CopyForm::Curl => Some(r.curl()),
        CopyForm::Fetch => Some(r.fetch()),
        CopyForm::Http => r.http(),
        CopyForm::Page => unreachable!("a page is composed above"),
    }
}

/// `row`'s detail lines, those of the engine's own record where it is `opened`, and what became of the proof the person
/// opened of it; a row whose list details it (a gap, a refused request) has none.
pub fn lines(
    row: &Row,
    opened: bool,
    run: Option<ProofRun>,
    works: bool,
    columns: usize,
) -> Vec<DetailLine> {
    let mut l = Lines::new(columns);
    match row {
        Row::Api(a) => api(&mut l, a),
        Row::Entry(e) => entry(&mut l, e),
        Row::Finding(f) => finding(&mut l, f, run),
        Row::Parked(p) => parked(&mut l, p, works),
        Row::Observed(o) => observed(&mut l, o),
        Row::Gap(_) | Row::Group(_) | Row::Refused(_) => {}
    }
    l.folded(opened)
}

/// An API row of `https://a.test` whose address each kind of source supplies a part of.
#[cfg(test)]
pub fn tests_row() -> ApiRow {
    use apiclient_view::identity::{Identity, Kind};
    use apiclient_view::surface::{Provenance, Segment};
    let span = |text: &str, root: Root| Segment {
        text: text.to_owned(),
        provenance: Provenance::Observed,
        root,
    };
    ApiRow {
        partition: "https://a.test".to_owned(),
        identity: Identity {
            kind: Kind::Endpoint,
            digest: 1,
        },
        class: RecordClass::SecurityApi,
        kind: apiclient_view::endpoint::RequestKind::Call,
        method: "GET".to_owned(),
        address: "/api/users/{id}/{t}{u}?v=1".to_owned(),
        resolved: None,
        operations: vec![],
        operations_by_example: false,
        sent_here: Default::default(),
        address_spans: vec![
            span("/api/users/", Root::Literal),
            span("{id}", Root::Attacker("location.search:id".to_owned())),
            span("/", Root::Literal),
            span("{t}", Root::Other("reply".to_owned())),
            span("{u}", Root::Unsourced),
            span("?v=1", Root::Literal),
        ],
        provenance: Provenance::Observed,
        driven: false,
        door: "fetch".to_owned(),
        address_class: "concolic".to_owned(),
        witness_class: "observed".to_owned(),
        address_root: AddressRoot::Sources("location.search:id".to_owned()),
        attacker: None,
        credentials: vec![],
        destinations: vec![],
        url_authority: UrlAuthority::Unknown,
        needs: None,
        part: apiclient_view::surface::AttackerPart {
            part: apiclient_view::surface::PartKind::Opened,
            victim_act: Some(false),
            triggers: vec![],
        },
        safe_method: true,
        assumes: None,
        input_class: None,
        params: vec![],
        headers: vec![],
        body: None,
        sightings: 1,
        witnesses: std::collections::BTreeMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMNS: usize = 45;
    use apiclient_view::surface::Segment;

    /// Senders one path needs together are named together.
    #[test]
    fn senders_of_one_path_are_named_together() {
        let pin = |equals: &str, subject: Option<&str>| SenderPin {
            principal: "message origin".to_owned(),
            equals: equals.to_owned(),
            kind: "string".to_owned(),
            loose: false,
            subject: subject.map(str::to_owned),
        };
        let a = pin("https://a.example", Some("message origin"));
        assert_eq!(
            senders(std::slice::from_ref(&a)),
            "a message from https://a.example"
        );
        assert_eq!(
            senders(&[a, pin("b.example", Some("message origin.host"))]),
            "messages from https://a.example and a sender whose message origin.host is b.example"
        );
    }

    /// An address some sources supplied states each span with the source it came from; a concrete one states no
    /// span.
    #[test]
    fn address_bytes_by_source() {
        let span = |text: &str, root: Root| Segment {
            text: text.to_owned(),
            provenance: Provenance::Observed,
            root,
        };
        let mut a = tests_row();
        let bytes = |a: &ApiRow| -> Vec<(String, String)> {
            let mut l = Lines::new(COLUMNS);
            api(&mut l, a);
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
                pair("attacker's", "{id} from location.search:id"),
                pair("the page's", "/"),
                pair("other source's", "{t} from reply"),
                pair("unsourced", "{u}"),
                pair("the page's", "?v=1"),
            ]
        );
        a.address_spans = vec![span("/api/users/42", Root::Literal)];
        assert_eq!(bytes(&a), []);
    }

    /// `witnessClass` reads as whether a pinned value may stand under the address, never as a verification, and
    /// a word outside endpoint.h's list as the engine wrote it.
    #[test]
    fn witness_class_reads_as_a_pinned_value() {
        assert_eq!(
            pinned_value("no-witness"),
            "none: the path pinned no source's value"
        );
        assert_eq!(
            pinned_value("may-rest-on"),
            "the address may rest on a value the engine pinned"
        );
        assert_eq!(pinned_value("observed"), "observed");
        // Every word endpoint.h's list spells is read.
        let h = include_str!("../../engine/host/solver/endpoint.h");
        let words: Vec<&str> = h
            .lines()
            .filter_map(|l| l.trim().strip_prefix("X(EPW_"))
            .filter_map(|l| l.split('"').nth(1))
            .collect();
        assert_eq!(words, ["unasked", "no-witness", "may-rest-on"]);
        assert!(words.iter().all(|w| pinned_value(w) != *w));
    }

    /// A request finding states the request that left and its egress signals, the destination as the signal
    /// beside Fetch's word, the empty string spelled as such.
    #[test]
    fn a_request_finding_states_its_egress_signals() {
        let mut l = Lines::new(COLUMNS);
        left_request(
            &mut l,
            &LeftRequest {
                method: "GET".to_owned(),
                url: "https://attacker.test/x".to_owned(),
                address_class: "concrete".to_owned(),
                destination: String::new(),
                destination_signal: "value",
                credentials: "include".to_owned(),
                url_authority: UrlAuthority::Unknown,
            },
        );
        let v: Vec<(bool, &str, &str)> =
            l.0.iter()
                .map(|x| (x.heading, x.label.as_str(), x.value.as_str()))
                .collect();
        assert_eq!(
            v,
            [
                (true, "Request that left", ""),
                (false, "method", "GET"),
                (false, "address", "https://attacker.test/x"),
                (false, "address class", "concrete"),
                (true, "Egress signals", ""),
                (false, "destination", "value (Fetch destination \"\")"),
                (false, "credentials", "include"),
                (false, "URL authority", "unknown"),
            ]
        );
    }

    /// A proof's marker is read where its witness states it, and nothing else is one.
    #[test]
    fn a_proofs_marker() {
        let w = |m: &str| {
            format!("<img onerror=void(top.opener||top).postMessage({m},String.fromCharCode(42))>")
        };
        assert_eq!(proof_marker(&w("123456789012345")), Some("123456789012345"));
        for m in ["023456789012345", "12345678901234", "12345678901234x", ""] {
            assert_eq!(proof_marker(&w(m)), None);
        }
        assert_eq!(proof_marker("alert(1)"), None);
    }

    /// A delivery's byte sets read one byte at a time, the space named, and an empty set as no byte.
    #[test]
    fn byte_sets() {
        let mut l = Lines::new(COLUMNS);
        let d = FindingDelivery {
            source_encodes: Some(" \"<>`".to_owned()),
            source_delivers: Some(String::new()),
            ..FindingDelivery::default()
        };
        transform(&mut l, &d);
        let sets: Vec<(&str, &str)> =
            l.0.iter()
                .filter(|x| !x.heading)
                .map(|x| (x.label.as_str(), x.value.as_str()))
                .collect();
        assert_eq!(
            sets,
            [
                ("browser encodes", "space \" < > `"),
                ("sink receives", "no byte")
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

    /// A value breaks at COLUMNS columns, a wide character taking two, and only its first line is labelled.
    #[test]
    fn values_wrap_by_columns() {
        assert_eq!(columns_in(crate::panel_document::WIDTH), COLUMNS);
        let mut l = Lines::new(COLUMNS);
        l.field("k", &"x".repeat(COLUMNS + 1));
        l.field("w", &"\u{6f22}".repeat(COLUMNS / 2 + 1));
        let v: Vec<(&str, usize)> =
            l.0.iter()
                .map(|x| (x.label.as_str(), x.value.chars().count()))
                .collect();
        assert_eq!(v, [("k", COLUMNS), ("", 1), ("w", COLUMNS / 2), ("", 1)]);
    }

    /// A label wider than its column wraps in it beside the value, after a space where one stands, so a source's
    /// name used as a label never runs into the value.
    #[test]
    fn labels_wrap_in_their_column() {
        let mut l = Lines::new(COLUMNS);
        l.field("message.data:009e6c283bed1f44", "string");
        l.field(
            "origin candidates",
            &format!("{} b", "a".repeat(COLUMNS - 1)),
        );
        let v: Vec<(&str, &str)> =
            l.0.iter()
                .map(|x| (x.label.as_str(), x.value.as_str()))
                .collect();
        let a = format!("{} ", "a".repeat(COLUMNS - 1));
        assert_eq!(
            v,
            [
                ("message.data:009", "string"),
                ("e6c283bed1f44", ""),
                ("origin ", a.as_str()),
                ("candidates", "b"),
            ]
        );
    }

    /// Every wrapped line fits its width but for a hanging space or a lone character wider than it, and the lines
    /// join back into the text.
    #[test]
    fn wrap_keeps_every_character() {
        let w = |s: &str| -> usize { s.chars().map(columns).sum() };
        for s in [
            "",
            " ",
            "a  b   c",
            " bbb\u{6f22}",
            "aaaa    b",
            "undefined | null | boolean | string | number | bigint | object",
            "\u{6f22}\u{6f22}a \u{6f22}\u{6f22}",
        ] {
            for width in 1..8 {
                let lines = wrap(s, width);
                assert_eq!(lines.concat(), s, "{s:?} at {width}");
                for line in &lines {
                    let text = line.trim_end_matches(' ');
                    assert!(
                        w(text) <= width || text.chars().count() == 1,
                        "{line:?} of {s:?} at {width}"
                    );
                }
            }
        }
    }

    /// A proof is an address to open where opening it is all the attacker does.
    #[test]
    fn an_opened_address() {
        let open = r##"{"step":"open","address":"https://v.test/#x"}"##;
        assert_eq!(
            opened_address(&format!("[{open}]")).as_deref(),
            Some("https://v.test/#x")
        );
        for other in [
            format!("[{open},{open}]"),
            r#"[{"step":"open","address":"https://v.test/","name":"n"}]"#.to_owned(),
            r#"[{"step":"post","address":"https://v.test/"}]"#.to_owned(),
            "[]".to_owned(),
            "torn".to_owned(),
        ] {
            assert_eq!(opened_address(&other), None, "{other}");
        }
    }

    /// The characters a browser encodes and those the sink receives are told apart where the page decodes them.
    #[test]
    fn a_source_the_page_decodes() {
        let received = |encodes: &str, delivers: &str| {
            let mut l = Lines::new(COLUMNS);
            let d = FindingDelivery {
                source_encodes: Some(encodes.to_owned()),
                source_delivers: Some(delivers.to_owned()),
                ..FindingDelivery::default()
            };
            transform(&mut l, &d);
            l.0.last().expect("a line").value.clone()
        };
        assert_eq!(received("<>", "<"), "<, which the page decodes");
        assert_eq!(received("<>", "'"), "'");
    }

    /// A PoC's steps are numbered with who performs each, and texts outside their grammar stand as written.
    #[test]
    fn poc_steps_are_numbered() {
        let mut l = Lines::new(COLUMNS);
        steps(
            &mut l,
            Some(r##"[{"kind":"click","target":"#go","type":"click"}]"##),
            Some(r#"[{"step":"open","address":"https://v.test/#x"}]"#),
        );
        steps(&mut l, Some("not json"), None);
        let v: Vec<(&str, &str)> =
            l.0.iter()
                .map(|x| (x.label.as_str(), x.value.as_str()))
                .collect();
        assert_eq!(
            v,
            [
                ("1 you", "Open https://v.test/#x"),
                ("2 you", "Click the element #go"),
                ("acts", "not json"),
            ]
        );
    }
}
