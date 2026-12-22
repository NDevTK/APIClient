//! A record's detail as the solver panel shows it: every computed fact of one record store row, in labelled
//! lines of a fixed width the panel pages through. A request record states its egress signals, what an attacker
//! source roots, its minimal input classes, the state it assumed, its params, and each witness with its
//! verification, its steps (poc_steps.rs) and the recipe; an entry point states its act, its listener, the
//! sources the act hands it and each path that reached it with its steps; a finding states its sink, source, the exact payload that fired, a request finding the
//! request that left with its egress signals, its delivery and its steps. Values are the engine's statements, so
//! a JSON text that does not parse is shown as its text, never asserted.

use apiclient_view::body::{Composed, NodeValue, Span};
use apiclient_view::surface::{
    AddressRoot, ApiRow, Assumed, BodyContent, Domain, EntryRow, EntryValue, FindingDelivery,
    FindingRow, InputClass, LeftRequest, Over, Performer, Proof, Provenance, RecordClass, Root,
    Row, UrlAuthority, Verification,
};

use crate::panel_document;
use crate::poc_steps::{self, Actor};

/// The advance of the face a label and a value are drawn in, in 2048ths of a CSS pixel: the engine's monospace
/// face (DejaVu Sans Mono, fonts/font_matching.c) advances 1233/2048 em, 6.62 pixels at the detail's 11px. Both
/// cells are drawn in it, so a column count is a width.
const ADVANCE: u32 = 11 * 1233;

/// How many columns a label holds, the label column's CSS width (the first whole pixel past them), and the gap
/// of about one column between a label and its value.
pub const LABEL_COLUMNS: usize = 16;
pub const LABEL_WIDTH: u32 = (LABEL_COLUMNS as u32 * ADVANCE).div_ceil(2048);
pub const LABEL_GAP: u32 = 6;

/// How many columns a value holds: the value column is the panel's width less its 1px left border, a line's two
/// 8px paddings, the label column and its gap, 311 CSS pixels, which fit 46 columns; 45 leave the line's end clear.
pub const COLUMNS: usize = 45;
const _: () = assert!(
    (COLUMNS as u32 + 1) * ADVANCE
        <= (panel_document::WIDTH - 1 - 2 * 8 - LABEL_WIDTH - LABEL_GAP) * 2048
);

/// One line of a detail: a heading, or a label and a value; a label wider than LABEL_COLUMNS or a value wider
/// than COLUMNS continues on the lines below, beside the other cell's continuation or nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailLine {
    pub heading: bool,
    pub label: String,
    pub value: String,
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

/// The detail being built.
#[derive(Default)]
pub struct Lines(pub Vec<DetailLine>);

impl Lines {
    pub fn heading(&mut self, h: &str) {
        self.0.push(DetailLine {
            heading: true,
            label: h.to_owned(),
            value: String::new(),
        });
    }

    /// `label` and `value`, each escaped and wrapped in its own column, side by side: the field takes the lines
    /// of the taller cell, and the other continues with empty lines.
    pub fn field(&mut self, label: &str, value: &str) {
        let mut labels = wrap(&escaped(label), LABEL_COLUMNS);
        let mut values = wrap(&escaped(value), COLUMNS);
        let n = labels.len().max(values.len());
        labels.resize(n, String::new());
        values.resize(n, String::new());
        for (label, value) in labels.into_iter().zip(values) {
            self.0.push(DetailLine {
                heading: false,
                label,
                value,
            });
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

fn provenance(p: Provenance) -> &'static str {
    match p {
        Provenance::Observed => "observed",
        Provenance::Derived => "derived",
        Provenance::Forced => "forced",
    }
}

fn input(c: InputClass) -> &'static str {
    match c {
        InputClass::Any => "any value",
        InputClass::Type => "a type",
        InputClass::Domain => "a string domain",
        InputClass::Exact => "one exact value",
    }
}

/// What an assumed decision is over, each population it names joined.
fn over(o: &[Over]) -> String {
    o.iter()
        .map(|x| match x {
            Over::State => "application state",
            Over::Attacker => "an attacker source",
            Over::Driven => "a driven call's input",
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// One assumed element of a witness as its `assumed` line states it.
fn assumed(x: &Assumed) -> String {
    match x {
        Assumed::Pin {
            source,
            value,
            kind,
        } => format!("{source} === {value} ({kind})"),
        Assumed::Branch {
            decision,
            taken,
            over: o,
        } => format!("{decision} taken {taken}, over {}", over(o)),
        Assumed::Outcome {
            decision,
            completion,
            over: o,
        } => format!("{decision} completes {completion}, over {}", over(o)),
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

/// What `d` claims of the value above it.
fn domain(l: &mut Lines, d: &Domain) {
    if !d.excludes.is_empty() {
        l.field("excludes", &d.excludes.join(", "));
    }
    for (label, b) in [("minimum", &d.minimum), ("maximum", &d.maximum)] {
        if let Some(b) = b {
            let incl = if b.inclusive {
                "inclusive"
            } else {
                "exclusive"
            };
            l.field(label, &format!("{} {incl}", b.value));
        }
    }
    for pr in &d.predicates {
        let holds = if pr.holds { "holds" } else { "fails" };
        l.field(
            "predicate",
            &format!("{}({}) {holds}", pr.method, pr.arguments.join(", ")),
        );
    }
    for e in &d.loosely_equals {
        l.field("== ", &format!("{} ({})", e.value, e.kind));
    }
    l.opt("input type", &d.input_type);
    l.opt("pattern", &d.pattern);
    for (label, n) in [("min length", d.min_length), ("max length", d.max_length)] {
        l.opt(label, &n.map(|n| n.to_string()));
    }
    if d.required {
        l.field("required", "yes");
    }
    for (value, text) in &d.options {
        l.field("option", &format!("{value} ({text})"));
    }
}

/// A value's text in order, an unknown with no example as its spelling.
fn spelled(spans: &[Span]) -> String {
    spans
        .iter()
        .filter_map(|s| {
            s.text
                .as_deref()
                .or(s.unknown.as_ref().map(|u| u.shape.as_str()))
        })
        .collect()
}

/// A body's nodes in order, each value under its name and what is known of it below.
fn composed(l: &mut Lines, b: &Composed) {
    for n in &b.nodes {
        let indent = "  ".repeat(n.depth.min(4));
        let name = n.name.as_ref().map_or("", |n| n.text.as_str());
        let label = format!("{indent}{name}");
        match &n.value {
            NodeValue::Object(k) => l.field(&label, &format!("object of {k}")),
            NodeValue::Array(k) => l.field(&label, &format!("array of {k}")),
            NodeValue::Fields(k) => l.field(&label, &format!("{k} fields")),
            NodeValue::Leaf(leaf) => {
                l.field(&label, &spelled(&leaf.spans));
                domain(l, &leaf.domain);
                for o in &leaf.others {
                    l.field("also seen", o);
                }
            }
            NodeValue::Bytes(spans) => {
                for s in spans {
                    let bytes = s.base64.as_deref().unwrap_or("not known");
                    let from = s.unknown.as_ref().map_or("", |u| u.shape.as_str());
                    l.field(&format!("{} bytes", s.length), &format!("{bytes} {from}"));
                    domain(l, &s.domain);
                }
            }
        }
    }
}

fn api(l: &mut Lines, a: &ApiRow) {
    l.heading("Request");
    l.field("class", class_name(a.class));
    l.field("method", &a.method);
    l.field("address", &a.address);
    l.field("origin", &a.partition);
    l.field("identity", &a.identity.to_string());
    l.field("provenance", provenance(a.provenance));
    if a.driven {
        l.field("reached", "in a drive of a function the page never called");
    }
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
                l.field(&i.source, input(i.class));
            }
        }
    }
    if let Some(sets) = &a.assumes {
        l.heading("Assumed state");
        for (k, set) in sets.iter().enumerate() {
            let v: Vec<String> = set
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
    if !a.params.is_empty() {
        l.heading("Params");
    }
    for p in &a.params {
        l.field(&p.name, &format!("{} in {}", p.value_class, p.location));
        for e in &p.examples {
            l.field(
                "example",
                &format!("{} ({})", e.text, provenance(e.provenance)),
            );
        }
        domain(l, &p.domain);
    }
    if !a.headers.is_empty() {
        l.heading("Headers");
    }
    for (name, value) in &a.headers {
        l.field(name, value);
    }
    if let Some(b) = &a.body {
        l.heading("Body");
        l.opt("type", &b.mime);
        match &b.content {
            BodyContent::Sent(s) => l.field("sent (base64)", s),
            BodyContent::Composed(c) => composed(l, c),
        }
    }
    for (k, w) in a.witnesses.iter().enumerate() {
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
        for x in &w.assumed {
            l.field("assumed", &assumed(x));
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

fn entry(l: &mut Lines, e: &EntryRow) {
    l.heading("Entry point");
    l.field("class", class_name(e.class));
    l.field("act", &e.act);
    l.field("event", &e.event_type);
    l.field("target", &e.target);
    l.opt("handler", &e.handler);
    l.field("listener", &e.listener);
    l.field("origin", &e.origin);
    l.field("identity", &e.identity.to_string());
    l.field(
        "performed by",
        match e.by {
            Performer::Attacker => "the attacker's document",
            Performer::Victim => "the victim, whom the attacker induces",
        },
    );
    l.opt("route", &e.route);
    l.opt("route refused", &e.route_refused);
    if !e.sources.is_empty() {
        l.heading("Sources the act hands it");
    }
    for s in &e.sources {
        let v = match &s.value {
            EntryValue::Js(types) => types.join(" | "),
            EntryValue::Bytes => "bytes".to_owned(),
        };
        l.field(&s.name, &v);
    }
    // Each path that reached it: the class it held of each source, and the acts that reached it as steps.
    for (k, path) in e.paths.iter().enumerate() {
        l.heading(&format!("Path {}", k + 1));
        if e.sources.is_empty() {
            l.field("sources", "none: the act hands the listener no source");
        }
        for (s, c) in e.sources.iter().zip(&path.classes) {
            l.field(&s.name, input(*c));
        }
        l.opt("not composed", &path.compose_refused);
        match &path.acts {
            Some(acts) => steps(l, Some(acts), None),
            None => l.field("steps", "a called member has no act a person performs"),
        }
    }
}

fn finding(l: &mut Lines, f: &FindingRow) {
    l.heading("Finding");
    l.field("class", class_name(f.class));
    l.field("sink", &f.sink);
    l.field("source", &f.source);
    l.field("payload", &f.poc);
    l.field("fires on", &f.fires_on);
    l.field(
        "verification",
        if f.server_claim {
            "fired in this page; it holds only if the server sends this page at the PoC's path"
        } else {
            "fire-verified"
        },
    );
    l.field("origin", &f.partition);
    l.field("identity", &f.identity.to_string());
    l.field("search", &format!("{} document re-runs", f.searched));
    if let Some(n) = f.delivery_probed {
        l.field("delivery probe", &format!("reached the sink in {n} runs"));
    }
    if let Some(r) = &f.request {
        left_request(l, r);
    }
    delivery(l, &f.delivery);
    l.opt("pinned sources", &f.pinned_sources);
    l.heading("Assumed state");
    let v: Vec<String> = f
        .assumes
        .iter()
        .map(|x| format!("{} {}", x.kind, x.name))
        .collect();
    l.field(
        "fired path",
        &if v.is_empty() {
            "nothing: observed state".to_owned()
        } else {
            v.join(", ")
        },
    );
    l.heading("Minimal input class");
    if f.input_class.is_empty() {
        l.field("sources", "none: the fire needs no attacker input");
    }
    for i in &f.input_class {
        l.field(&i.source, input(i.class));
    }
    l.heading("Steps");
    steps(l, f.acts.as_deref(), Some(&f.attack));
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

/// The source's declared delivery a finding or a parked search states, under its heading.
pub fn delivery(l: &mut Lines, d: &FindingDelivery) {
    l.heading("Delivery");
    l.opt("kind", &d.kind);
    l.opt("prefix", &d.prefix);
    l.opt("key", &d.key);
    l.opt("source encodes", &d.source_encodes.as_deref().map(byte_set));
    l.opt(
        "source delivers",
        &d.source_delivers.as_deref().map(byte_set),
    );
    if let Some(r) = &d.message_routes {
        l.field("message routes", &r.join(", "));
    }
    l.opt("attacker policy", &d.attacker_policy);
    l.opt("precondition", &d.precondition);
    l.opt("principal", &d.principal_demand);
    l.opt("principal pins", &d.principal_pins);
    l.opt("origin candidates", &d.origin_candidates);
}

/// `row`'s detail lines; a row that is no record (a gap, a parked search, a passive exchange) has none.
pub fn lines(row: &Row) -> Vec<DetailLine> {
    let mut l = Lines::default();
    match row {
        Row::Api(a) => api(&mut l, a),
        Row::Entry(e) => entry(&mut l, e),
        Row::Finding(f) => finding(&mut l, f),
        Row::Gap(_) | Row::Parked(_) | Row::Passive(_) | Row::Refused(_) => {}
    }
    l.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::identity::{Identity, Kind};
    use apiclient_view::surface::Segment;

    /// An address some sources supplied states each span with the source it came from; a concrete one states no
    /// span.
    #[test]
    fn address_bytes_by_source() {
        let span = |text: &str, root: Root| Segment {
            text: text.to_owned(),
            provenance: Provenance::Observed,
            root,
        };
        let mut a = ApiRow {
            partition: "https://a.test".to_owned(),
            identity: Identity {
                kind: Kind::Endpoint,
                digest: 1,
            },
            class: RecordClass::SecurityApi,
            method: "GET".to_owned(),
            address: "/api/users/{id}/{t}{u}?v=1".to_owned(),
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
            assumes: None,
            input_class: None,
            params: vec![],
            headers: vec![],
            body: None,
            witnesses: vec![],
        };
        let bytes = |a: &ApiRow| -> Vec<(String, String)> {
            let mut l = Lines::default();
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

    /// An assumed decision states what it is over, so a decision over a driven call's input reads apart from one
    /// over application state, and a mixed subject names both.
    #[test]
    fn an_assumed_decision_states_what_it_is_over() {
        assert_eq!(
            assumed(&Assumed::Branch {
                decision: "{orphan1.arg0}.detail === Symbol(\"skip\")".to_owned(),
                taken: false,
                over: vec![Over::Driven],
            }),
            "{orphan1.arg0}.detail === Symbol(\"skip\") taken false, over a driven call's input"
        );
        assert_eq!(
            assumed(&Assumed::Outcome {
                decision: "JSON.parse({cfg})".to_owned(),
                completion: 1,
                over: vec![Over::State, Over::Driven],
            }),
            "JSON.parse({cfg}) completes 1, over application state and a driven call's input"
        );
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
        let mut l = Lines::default();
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

    /// A delivery's byte sets read one byte at a time, the space named, and an empty set as no byte.
    #[test]
    fn byte_sets() {
        let mut l = Lines::default();
        let d = FindingDelivery {
            source_encodes: Some(" \"<>`".to_owned()),
            source_delivers: Some(String::new()),
            ..FindingDelivery::default()
        };
        delivery(&mut l, &d);
        let sets: Vec<(&str, &str)> =
            l.0.iter()
                .filter(|x| !x.heading)
                .map(|x| (x.label.as_str(), x.value.as_str()))
                .collect();
        assert_eq!(
            sets,
            [
                ("source encodes", "space \" < > `"),
                ("source delivers", "no byte")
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
        let mut l = Lines::default();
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
        let mut l = Lines::default();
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

    /// A PoC's steps are numbered with who performs each, and texts outside their grammar stand as written.
    #[test]
    fn poc_steps_are_numbered() {
        let mut l = Lines::default();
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
