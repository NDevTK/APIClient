//! The solver panel's Findings and API lists as the zone keeps them: the record store's rows of each folded from the feed
//! as they land, in sections a person can fold, passed through the text filter, sorted, and scrolled through a window of
//! row slots, with the selected row's detail (record_detail.rs) in the list's place. An unproven search stands under the
//! proven findings, in a section that says it is no verdict. The panel shows the rows the last view handed it; an intent
//! is validated against those rows, so a click names the row the person saw in its slot.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use apiclient_view::body::NodeValue;
use apiclient_view::endpoint::{ObservedRequest, ObservedRow, Outcome, RequestKind};
use apiclient_view::surface::{
    ApiRow, Body, BodyContent, Change, EntryRow, Feed, FindingRow, ParkedRow, Performer,
    Provenance, RecordClass, Row, RowKey,
};
use apiclient_zone::record_store::RecordStore;

use apiclient_window::clipboard;

use crate::panel_document::{
    self, Detail, PanelIntent, PanelState, RowRef, RowTone, RowView, Section, Sort, Tab,
};
use crate::person_send::Speaker;
use crate::record_detail::{self, Act, COPY_FORMS, CopyForm, Lines, ProofRun};
use crate::request_text::RequestText;
use crate::send_form::{SendForm, SendView};
use crate::text_filter::Words;

/// A row's place in the list: its section, whether it rests on a claim about the server, its sort value (its address where
/// that sorts, and the order the product learned it in), and the row.
type Place = (Section, bool, (String, u64), RowKey);

/// What the list knows of one row.
#[derive(Debug)]
struct Record {
    section: Section,
    /// The row, its `sub` empty: that line is `said`, less what its section's heading says of every row.
    view: RowView,
    said: Vec<String>,
    /// The order the product learned it in, from the fold's first sight of it.
    learned: u64,
    /// A finding whose attack holds only where the server sends this page at another path, which follows every one that
    /// states no such claim.
    server_claim: bool,
    /// What the text filter reads, in lower case: the row's own words and the engine's.
    text: String,
}

/// What a section's rows come to, so a state is drawn from the rows in view and no others.
#[derive(Debug, Default)]
struct Tally {
    /// How many rows of it the store holds.
    held: usize,
    /// How many of them the filter passes, and how many of those say each line.
    passed: usize,
    says: HashMap<String, usize>,
}

impl Tally {
    /// A row the filter passes that says `said`, listed or taken off the list.
    fn list(&mut self, said: &[String], listed: bool) {
        let by = |n: &mut usize| *n = if listed { *n + 1 } else { *n - 1 };
        by(&mut self.passed);
        for line in said {
            by(self.says.entry(line.clone()).or_insert(0));
        }
        self.says.retain(|_, n| *n > 0);
    }

    /// The lines of `said`, one listed row's, that its section's heading says once for every row of it.
    fn common<'a>(&self, said: &'a [String]) -> Vec<&'a str> {
        let every = |x: &&String| self.passed > 1 && self.says.get(*x) == Some(&self.passed);
        said.iter().filter(every).map(String::as_str).collect()
    }
}

/// Where a pager moved the view it showed: the list's first row, or the detail's first line.
pub enum Paged {
    List(usize),
    Detail(usize),
}

/// The view of the panel that showed `seen` in `slots` slots moved by `by` rows or lines, at most to the one that ends
/// with the last; None where it stands there already.
pub fn moved(seen: &PanelState, slots: usize, by: isize) -> Option<Paged> {
    let (first, total, n) = match &seen.detail {
        Some(d) => (d.first, d.total, panel_document::lines(slots)),
        None => (seen.first, seen.total, slots),
    };
    let last = total.saturating_sub(n).max(first);
    let to = first.saturating_add_signed(by).min(last);
    (to != first).then_some(match seen.detail {
        Some(_) => Paged::Detail(to),
        None => Paged::List(to),
    })
}

#[derive(Debug)]
pub struct RecordList {
    /// Which tab's rows it holds: Findings or Api.
    tab: Tab,
    /// The feed revision folded.
    seen: u64,
    learned: u64,
    records: HashMap<RowKey, Record>,
    words: Words,
    sort: Sort,
    /// The rows the filter passes, in list order.
    list: BTreeSet<Place>,
    /// The sections the person sees folded: while no filter is set, and while one is, which looks into every section.
    folded: [BTreeSet<Section>; 2],
    /// Each section that held a row.
    tallies: BTreeMap<Section, Tally>,
    first: usize,
    selected: Option<RowKey>,
    /// Whether the selected row's detail is shown in place of the list, and its first line in view.
    detail: bool,
    detail_first: usize,
    /// The copy of the shown record the person asked for, and what the last one did.
    copy: Option<CopyForm>,
    said: String,
    /// The Send form of the shown record, where the person opened it, and whether they asked to send it.
    form: Option<SendView>,
    send: bool,
    opening: bool,
    /// Whether the person has the engine's own record of a detail opened.
    engine_record: bool,
    /// Whether the person asked for the shown finding's address to be opened.
    open: bool,
    /// The finding whose proof the person opened last, and what became of it.
    proof: Option<(RowKey, ProofRun)>,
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

/// When the page sends `a`, what an attacker chooses of it, and whether it spends the person's session, each in a few
/// words.
fn when_sent(a: &ApiRow) -> Vec<String> {
    let mut said = vec![match (a.driven, a.provenance) {
        (true, _) => "in code this visit did not run".to_owned(),
        (_, Provenance::Observed) => "sent on this visit".to_owned(),
        (_, Provenance::Derived) => "sent by the page's code".to_owned(),
        (_, Provenance::Forced) => "behind a check this visit did not pass".to_owned(),
    }];
    let acts = a.witnesses.iter().flatten().find_map(|w| w.acts.as_deref());
    said.extend(acts.and_then(after_acts));
    said.extend(a.body.as_ref().and_then(fields_sent));
    if let Some(r) = &a.attacker {
        let part = if r.address.is_some() {
            "the address"
        } else if r.body.is_empty() {
            "a header"
        } else {
            "the body"
        };
        said.push(format!("an attacker chooses {part}"));
    }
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

/// What the person's page sent to an endpoint.
fn observed(o: &ObservedRow) -> Record {
    let mut said = vec!["sent by this page".to_owned()];
    if o.exchanges > 1 {
        said.push(format!("{} times", o.exchanges));
    }
    // What came back, each kind once.
    let answer = |r: &ObservedRequest| match &r.outcome {
        Outcome::Answered { status, .. } => format!("answered {status}"),
        Outcome::NetworkError(_) => "not answered".to_owned(),
        Outcome::Declined(_) => "held back".to_owned(),
    };
    let answers: BTreeSet<String> = o.requests.iter().map(answer).collect();
    said.extend(answers);
    let fields: BTreeSet<String> = o
        .requests
        .iter()
        .filter_map(|r| fields_sent(r.body.as_ref()?))
        .collect();
    said.extend(fields);
    if o.requests.iter().any(|r| !r.cookies.is_empty()) {
        said.push("with cookies".to_owned());
    }
    let main = record_detail::observed_address(o);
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
        server_claim: false,
        text,
    }
}

fn api(a: &ApiRow) -> Record {
    let r = RequestText::new(a);
    let own = r.template.strip_prefix(&a.partition).unwrap_or(&r.template);
    let said = when_sent(a);
    let mut engine: Vec<&str> = vec![&a.address, &a.partition, &a.door, &r.address];
    engine.extend(a.params.iter().map(|p| p.name.as_str()));
    engine.extend(a.headers.iter().flat_map(|(n, v)| [n.as_str(), v]));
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
        // A method the page computes from an unknown is no word of the reader's.
        lead: if a.method.contains('{') {
            "<method>".to_owned()
        } else {
            a.method.clone()
        },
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
        server_claim: false,
        text,
    }
}

fn entry(e: &EntryRow) -> Record {
    let by = match e.by {
        Performer::Victim => "a person has to do it",
        Performer::Attacker => "another page can do it",
    };
    let from: Vec<&str> = e.sources.iter().map(|s| s.name.as_str()).collect();
    let mut said = vec![by.to_owned()];
    if !from.is_empty() {
        said.push(format!("hands the page {}", from.join(", ")));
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
        section: Section::EntryPoints,
        view,
        said,
        learned: 0,
        server_claim: false,
        text,
    }
}

fn finding(f: &FindingRow) -> Record {
    let mut said = vec![];
    if f.server_claim {
        said.push("only if the server sends this page there".to_owned());
    }
    said.push(match &f.request {
        Some(r) => format!("{} {}", r.method, r.url),
        None => format!("through {}", f.sink),
    });
    said.push(if record_detail::opened_address(&f.attack).is_some() {
        "one link proves it".to_owned()
    } else {
        "proven in several steps".to_owned()
    });
    if !f.assumes.is_empty() {
        said.push("needs a state this visit did not have".to_owned());
    }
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
        server_claim: f.server_claim,
        text,
    }
}

/// `n` `thing`s, in the singular for one.
pub fn counted(n: u64, thing: &str) -> String {
    format!("{n} {thing}{}", if n == 1 { "" } else { "s" })
}

fn parked(p: &ParkedRow) -> Record {
    let sums = |(t, r), s: &apiclient_view::surface::ParkedSearch| (t + s.tried, r + s.reached);
    let (tried, reached) = p.searches.iter().fold((0, 0), sums);
    let mut said = vec![format!(
        "{} tried, {reached} arrived there",
        counted(tried, "payload")
    )];
    // Each directive once, however many policies and instances it refused a breakout in.
    let blocks = p.searches.iter().flat_map(|s| &s.policy_blocks);
    let directives: BTreeSet<&str> = blocks.map(|b| b.directive.as_str()).collect();
    said.extend(directives.iter().map(|d| format!("blocked by {d}")));
    if p.searches.iter().any(|s| !s.sender_demand.is_empty()) {
        said.push("waits on a sender".to_owned());
    }
    let view = RowView {
        key: RowRef::Row(RowKey::Parked(p.partition.clone(), p.search.clone())),
        lead: String::new(),
        main: record_detail::parked_sentence(p),
        sub: String::new(),
        tone: RowTone::Attacker,
    };
    let text = lower(&[
        &view.main,
        &said.join("\n"),
        &p.search.sink,
        &p.search.source,
        &p.partition,
        "not proven",
    ]);
    Record {
        section: Section::Unproven,
        view,
        said,
        learned: 0,
        server_claim: false,
        text,
    }
}

/// The heading of `s`, which holds `n` rows the filter passes, all of which say `common`.
fn heading(s: Section, n: usize, common: &[&str], folded: bool) -> RowView {
    let arrow = if folded { '\u{25b8}' } else { '\u{25be}' };
    let (name, sub) = panel_document::section_words(s);
    RowView {
        key: RowRef::Section(s),
        lead: String::new(),
        main: format!("{arrow} {name} ({n})"),
        sub: if common.is_empty() {
            sub.to_owned()
        } else {
            format!("each {}", common.join(" \u{B7} "))
        },
        tone: RowTone::Heading,
    }
}

impl RecordList {
    pub fn new(tab: Tab) -> RecordList {
        debug_assert!(
            matches!(tab, Tab::Findings | Tab::Api),
            "{tab:?} lists no records"
        );
        RecordList {
            tab,
            seen: 0,
            learned: 0,
            records: HashMap::new(),
            words: Words::default(),
            sort: Sort::Address,
            list: BTreeSet::new(),
            // What names no endpoint is a heading with its count until the person looks into it.
            folded: [
                BTreeSet::from([Section::Pages, Section::Undetermined, Section::Assets]),
                BTreeSet::new(),
            ],
            tallies: BTreeMap::new(),
            first: 0,
            selected: None,
            detail: false,
            detail_first: 0,
            copy: None,
            said: String::new(),
            form: None,
            send: false,
            opening: false,
            engine_record: false,
            open: false,
            proof: None,
        }
    }

    /// The row's place under the current sort. A finding stands where it was learned.
    fn place(&self, key: &RowKey, r: &Record) -> Place {
        let by = if self.tab == Tab::Api && self.sort == Sort::Address {
            format!("{}\n{}", r.view.main, r.view.lead)
        } else {
            String::new()
        };
        (r.section, r.server_claim, (by, r.learned), key.clone())
    }

    /// The list rebuilt from the rows, after the filter or the sort changed; the view returns to the top.
    fn rebuild(&mut self) {
        self.list = self
            .records
            .iter()
            .filter(|(_, r)| self.words.pass(&r.text))
            .map(|(k, r)| self.place(k, r))
            .collect();
        for t in self.tallies.values_mut() {
            (t.passed, t.says) = (0, HashMap::new());
        }
        for p in &self.list {
            let t = self.tallies.get_mut(&p.0).expect("a held row is tallied");
            t.list(&self.records[&p.3].said, true);
        }
        self.first = 0;
    }

    pub fn filter(&mut self, words: &Words) {
        if self.words != *words {
            if self.words.is_empty() {
                self.folded[1].clear();
            }
            self.words = words.clone();
            self.rebuild();
        }
    }

    /// What the tab lists of `row`, None where another list does.
    fn record(&self, row: &Row) -> Option<Record> {
        match (self.tab, row) {
            (Tab::Api, Row::Api(a)) => Some(api(a)),
            (Tab::Api, Row::Entry(e)) => Some(entry(e)),
            (Tab::Api, Row::Observed(o)) => Some(observed(o)),
            (Tab::Findings, Row::Finding(f)) => Some(finding(f)),
            (Tab::Findings, Row::Parked(p)) => Some(parked(p)),
            _ => None,
        }
    }

    /// The feed's changes since the last fold folded in; whether any reached the list.
    pub fn fold(&mut self, feed: &Feed) -> bool {
        if feed.revision() == self.seen {
            return false;
        }
        let mut any = false;
        for change in feed.changes_since(self.seen) {
            let (key, record) = match &change {
                Change::Upsert(row) => (row.key(), self.record(row)),
                Change::Removed(key) => (key.clone(), None),
            };
            let old = self.records.remove(&key);
            if let Some(o) = &old {
                let place = self.place(&key, o);
                let t = self
                    .tallies
                    .get_mut(&o.section)
                    .expect("a held row is tallied");
                t.held -= 1;
                if self.list.remove(&place) {
                    t.list(&o.said, false);
                }
            }
            any |= old.is_some() || record.is_some();
            match record {
                Some(mut r) => {
                    r.learned = old.map_or_else(
                        || {
                            self.learned += 1;
                            self.learned
                        },
                        |o| o.learned,
                    );
                    let place = self.place(&key, &r);
                    let t = self.tallies.entry(r.section).or_default();
                    t.held += 1;
                    if self.words.pass(&r.text) {
                        t.list(&r.said, true);
                        self.list.insert(place);
                    }
                    self.records.insert(key, r);
                }
                // A removed row's detail stays open, saying it has gone, until the person leaves it.
                None if self.selected.as_ref() == Some(&key) && !self.detail => {
                    self.selected = None;
                }
                None => {}
            }
        }
        self.seen = feed.revision();
        // A shrinking list keeps its last page in view.
        self.first = self.first.min(self.total().saturating_sub(1));
        any
    }

    /// How many rows of `s` the store holds, and how many of them the filter passes.
    pub fn count(&self, s: Section) -> (usize, usize) {
        self.tallies.get(&s).map_or((0, 0), |t| (t.held, t.passed))
    }

    /// The sections that show their heading alone.
    fn folds(&self) -> &BTreeSet<Section> {
        &self.folded[usize::from(!self.words.is_empty())]
    }

    /// Each section that lists a row, in the list's order.
    fn sections(&self) -> impl Iterator<Item = (Section, &Tally)> {
        let listed = self.tallies.iter().filter(|(_, t)| t.passed > 0);
        listed.map(|(s, t)| (*s, t))
    }

    /// How many rows the list shows, each section's heading and the rows of those not folded.
    fn total(&self) -> usize {
        self.sections()
            .map(|(s, t)| {
                1 + if self.folds().contains(&s) {
                    0
                } else {
                    t.passed
                }
            })
            .sum()
    }

    /// The rows in `slots` slots from the first in view.
    fn rows(&self, slots: usize) -> Vec<RowView> {
        let mut rows = Vec::new();
        // The list's position of the section's heading.
        let mut at = 0;
        let mut places = self.list.iter().peekable();
        for (s, t) in self.sections() {
            let folded = self.folds().contains(&s);
            let said = |p: &Place| &self.records[&p.3].said;
            let one = said(places.peek().expect("a section lists its rows"));
            let common = t.common(one);
            if at >= self.first && rows.len() < slots {
                rows.push(heading(s, t.passed, &common, folded));
            }
            // A step past a row that is not shown reads no record of it.
            let above = if folded {
                t.passed
            } else {
                self.first.saturating_sub(at + 1).min(t.passed)
            };
            if above > 0 {
                places.nth(above - 1);
            }
            for p in places
                .by_ref()
                .take((t.passed - above).min(slots - rows.len()))
            {
                let own = said(p).iter().map(String::as_str);
                let own: Vec<&str> = own.filter(|x| !common.contains(x)).collect();
                rows.push(RowView {
                    sub: own.join(" \u{B7} "),
                    ..self.records[&p.3].view.clone()
                });
            }
            if rows.len() == slots {
                break;
            }
            at += 1 + if folded { 0 } else { t.passed };
        }
        rows
    }

    /// The selected row's detail from `feed`, the window of it from its offset in `n` lines.
    fn detail(&self, feed: &Feed, n: usize, speakers: &[Speaker]) -> Option<Detail> {
        if !self.detail {
            return None;
        }
        let key = self
            .selected
            .as_ref()
            .expect("a detail is shown of the selected row");
        let row = feed.get(key);
        let lines = match &self.form {
            None => row
                .map(|r| record_detail::lines(r, self.engine_record, self.proof_of(key)))
                .unwrap_or_default(),
            Some(form) => {
                let mut l = Lines::default();
                form.lines(&mut l, speakers);
                l.0
            }
        };
        let title = row.map_or_else(|| "It is gone".to_owned(), record_detail::title);
        let first = self.detail_first.min(lines.len().saturating_sub(1));
        Some(Detail {
            title,
            total: lines.len(),
            lines: lines.into_iter().skip(first).take(n).collect(),
            first,
            gone: row.is_none(),
            grant: None,
            send: match (&self.form, row) {
                (Some(_), _) => Some("Send"),
                (None, Some(Row::Api(a))) => SendForm::new(a).map(|_| "Send\u{2026}"),
                // A page's navigation or a file's load is no request its code composes.
                (None, Some(Row::Observed(o))) if o.kind == RequestKind::Call => {
                    SendForm::sent(&o.key.method, &o.requests[0]).map(|_| "Send\u{2026}")
                }
                (None, _) => None,
            },
            form: self.form.is_some(),
            copies: row
                .filter(|_| clipboard::AVAILABLE && self.form.is_none())
                .map(|r| {
                    COPY_FORMS
                        .iter()
                        .map(|(f, _)| *f)
                        .filter(|f| record_detail::copy(r, *f).is_some())
                        .collect()
                })
                .unwrap_or_default(),
            open: matches!(row, Some(Row::Finding(f)) if record_detail::opened_address(&f.attack).is_some()
                && record_detail::proof_marker(&f.poc).is_some()),
            said: self.said.clone(),
        })
    }

    /// The panel's state with `slots` row slots, a selected row's detail read from `feed`.
    pub fn view(&self, slots: usize, feed: &Feed, speakers: &[Speaker]) -> PanelState {
        let rows = self.rows(slots);
        let selected = self.selected.as_ref().and_then(|key| {
            rows.iter()
                .position(|v| matches!(&v.key, RowRef::Row(k) if k == key))
        });
        PanelState {
            sort: (self.tab == Tab::Api).then_some(self.sort),
            selected,
            first: self.first,
            total: self.total(),
            detail: self.detail(feed, panel_document::lines(slots), speakers),
            ..PanelState::of(self.tab, rows)
        }
    }

    /// What became of the proof of finding `key`, where it is the one the person opened last.
    fn proof_of(&self, key: &RowKey) -> Option<ProofRun> {
        let (opened, run) = self.proof.as_ref()?;
        (opened == key).then_some(*run)
    }

    /// The opened proof is now `run`: it runs, its page loads without it or never does, or it runs after the load.
    pub fn proof_is(&mut self, run: ProofRun) {
        if let Some((_, held)) = &mut self.proof
            && matches!(
                (*held, run),
                (ProofRun::Opening, _) | (ProofRun::NotRun, ProofRun::Ran)
            )
        {
            *held = run;
        }
    }

    /// The address the person asked to open, of the shown finding as it stands in `feed`, with its proof's marker.
    pub fn take_opened(&mut self, feed: &Feed) -> Option<(String, String)> {
        let key = self
            .selected
            .as_ref()
            .filter(|_| std::mem::take(&mut self.open))?;
        match feed.get(key)? {
            Row::Finding(f) => {
                let marker = record_detail::proof_marker(&f.poc)?.to_owned();
                let address = record_detail::opened_address(&f.attack)?;
                self.proof = Some((key.clone(), ProofRun::Opening));
                Some((address, marker))
            }
            _ => None,
        }
    }

    /// The person went on outside the panel: what they typed is the field's.
    pub fn leave_field(&mut self) {
        if let Some(f) = &mut self.form {
            f.commit();
        }
    }

    /// Whether a field of the Send form takes the person's keys.
    pub fn typing(&self) -> bool {
        self.form.as_ref().is_some_and(|f| f.editing.is_some())
    }

    pub fn key(&mut self, k: &apiclient_window::Key) {
        if let Some(f) = &mut self.form {
            f.key(k);
        }
    }

    pub fn form_mut(&mut self) -> Option<&mut SendView> {
        self.form.as_mut()
    }

    /// Whether the person asked to send the form's request since this was last asked.
    pub fn take_send(&mut self) -> bool {
        std::mem::take(&mut self.send)
    }

    /// Whether the person asked to follow the redirect the form's send stopped at, since this was last asked.
    pub fn take_follow(&mut self) -> bool {
        self.form
            .as_mut()
            .is_some_and(|f| std::mem::take(&mut f.follow))
    }

    /// The Send form of the shown record, as it stands in `store`, opened where the person asked for it.
    pub fn open_form(&mut self, store: &RecordStore) {
        let Some(key) = self
            .selected
            .as_ref()
            .filter(|_| std::mem::take(&mut self.opening))
        else {
            return;
        };
        let form = match store.feed().get(key) {
            Some(Row::Api(a)) => {
                SendForm::new(a).map(|f| SendView::new(f, store.seen_in(key).to_vec()))
            }
            // The first of its requests, which a copy takes too.
            Some(Row::Observed(o)) => SendForm::sent(&o.key.method, &o.requests[0]).map(|f| {
                let mut v = SendView::new(f, store.sent_by(&o.key, 0).to_vec());
                v.cookies = !o.requests[0].cookies.is_empty();
                v
            }),
            _ => None,
        };
        if form.is_some() {
            self.form = form;
            self.detail_first = 0;
        }
    }

    /// The copy the person asked for put on the clipboard, as the row stands in `feed`; whether there was one.
    pub fn copied(&mut self, feed: &Feed) -> bool {
        let (Some(form), Some(key)) = (self.copy.take(), &self.selected) else {
            return false;
        };
        let text = feed.get(key).and_then(|row| record_detail::copy(row, form));
        self.said = match text.map(|t| clipboard::write_text(&t)) {
            Some(Ok(())) => "copied".to_owned(),
            Some(Err(why)) => format!("not copied: {why}"),
            None => "not copied: the record is gone".to_owned(),
        };
        true
    }

    /// The view moved to start where `to` says.
    pub fn show_from(&mut self, to: Paged) {
        match to {
            Paged::List(first) => self.first = first.min(self.total().saturating_sub(1)),
            Paged::Detail(first) => self.detail_first = first,
        }
    }

    /// The person's `intent` on the panel that showed `seen`, validated against it: an intent
    /// the shown state does not offer (a slot it left empty, a pager it disabled) is refused.
    pub fn act(&mut self, intent: PanelIntent, seen: &PanelState) -> Result<(), String> {
        let list_shown = seen.detail.is_none();
        self.said.clear();
        match intent {
            PanelIntent::Copy(form) => {
                let offered = seen
                    .detail
                    .as_ref()
                    .is_some_and(|d| d.copies.contains(&form));
                if !offered {
                    return Err("the panel offered no such copy".to_owned());
                }
                self.copy = Some(form);
            }
            PanelIntent::Open => {
                if !seen.detail.as_ref().is_some_and(|d| d.open) {
                    return Err("the panel offered no address to open".to_owned());
                }
                self.open = true;
            }
            PanelIntent::Sort | PanelIntent::Row(_) if !list_shown => {
                return Err("the panel showed a detail, not the list".to_owned());
            }
            PanelIntent::Sort if seen.sort.is_none() => {
                return Err("the panel offered no sort".to_owned());
            }
            PanelIntent::Sort => {
                self.sort = match self.sort {
                    Sort::Address => Sort::Learned,
                    Sort::Learned => Sort::Address,
                };
                self.rebuild();
            }
            PanelIntent::List if list_shown => {
                return Err("the panel showed the list".to_owned());
            }
            PanelIntent::List if self.form.is_some() => {
                self.form = None;
                self.detail_first = 0;
            }
            PanelIntent::List => self.detail = false,
            PanelIntent::Send => {
                let offered = seen.detail.as_ref().map(|d| (d.send, d.form));
                match offered {
                    Some((Some(_), form)) if form == self.form.is_some() => {
                        self.send = form;
                        self.opening = !form;
                    }
                    _ => return Err("the panel offered no send".to_owned()),
                }
            }
            PanelIntent::Line(k) => {
                let line = seen.detail.as_ref().and_then(|d| d.lines.get(k));
                let act = line.and_then(|l| l.act);
                match (act, &mut self.form) {
                    (Some(Act::Form(a)), Some(form)) => form.act(a),
                    (Some(Act::EngineRecord), None) => self.engine_record = !self.engine_record,
                    _ => return Err(format!("the line in slot {k} does nothing")),
                }
            }
            PanelIntent::Grant => {
                return Err("a record's detail offers no grant".to_owned());
            }
            PanelIntent::Row(k) => {
                let v = seen
                    .rows
                    .get(k)
                    .ok_or_else(|| format!("slot {k} showed no row"))?;
                match &v.key {
                    RowRef::Section(s) => {
                        let folds = &mut self.folded[usize::from(!self.words.is_empty())];
                        if !folds.remove(s) {
                            folds.insert(*s);
                        }
                        self.first = self.first.min(self.total().saturating_sub(1));
                    }
                    RowRef::Row(key) if self.records.contains_key(key) => {
                        self.selected = Some(key.clone());
                        self.detail = true;
                        self.detail_first = 0;
                    }
                    RowRef::Row(_) => {
                        return Err("the row the slot showed is no longer in the store".to_owned());
                    }
                    RowRef::Refusal { .. } | RowRef::Gap(_) => {
                        return Err(format!("slot {k} showed another list's row"));
                    }
                }
            }
            PanelIntent::Close
            | PanelIntent::Tab(_)
            | PanelIntent::Filter
            | PanelIntent::FilterClear
            | PanelIntent::PageUp
            | PanelIntent::PageDown => {
                unreachable!(
                    "the panel's close, tabs, filter and pagers are the session's PanelView's to answer"
                )
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::endpoint::{GroupKey, Part};
    use apiclient_view::identity::{Identity, Kind};
    use apiclient_view::surface::{
        AddressRoot, Domain, Example, FindingDelivery, LeftRequest, Param, Root, Search, Segment,
        UrlAuthority, Verification, Witness,
    };

    fn api(digest: u128, address: &str) -> Row {
        Row::Api(Box::new(ApiRow {
            partition: "https://a.test".to_owned(),
            identity: Identity {
                kind: Kind::Endpoint,
                digest,
            },
            class: RecordClass::PlainApi,
            kind: RequestKind::Call,
            method: "GET".to_owned(),
            address: address.to_owned(),
            resolved: None,
            operations: vec![],
            address_spans: vec![Segment {
                text: address.to_owned(),
                provenance: Provenance::Observed,
                root: Root::Literal,
            }],
            provenance: Provenance::Observed,
            driven: false,
            door: "fetch".to_owned(),
            address_class: "concrete".to_owned(),
            witness_class: "observed".to_owned(),
            address_root: AddressRoot::Concrete,
            attacker: None,
            credentials: vec![Some("include".to_owned())],
            destinations: vec![],
            url_authority: UrlAuthority::Unknown,
            needs: None,
            assumes: None,
            input_class: None,
            params: vec![],
            headers: vec![],
            body: None,
            witnesses: vec![Some(std::sync::Arc::new(Witness {
                verification: Verification::Candidate,
                world: "w".to_owned(),
                work: 1,
                acts: None,
                assumed: apiclient_view::assumptions::AssumptionLog::default()
                    .set(0, apiclient_view::assumptions::FactList::Assumed)
                    .expect("the empty set"),
                proof: None,
            }))],
        }))
    }

    fn mains(s: &PanelState) -> Vec<&str> {
        s.rows.iter().map(|r| r.main.as_str()).collect()
    }

    /// A finding row, a request finding where `request` states the request that left.
    fn finding_row(digest: u128, request: Option<LeftRequest>, server_claim: bool) -> Row {
        Row::Finding(Box::new(FindingRow {
            partition: "https://a.test".to_owned(),
            identity: Identity {
                kind: Kind::Finding,
                digest,
            },
            class: if request.is_some() {
                RecordClass::RequestFinding
            } else {
                RecordClass::SinkFinding
            },
            sink: if request.is_some() {
                "request"
            } else {
                "innerHTML"
            }
            .to_owned(),
            source: "location.hash".to_owned(),
            poc: "x".to_owned(),
            fires_on: "f".to_owned(),
            request,
            searched: 1,
            delivery_probed: None,
            delivery: FindingDelivery::default(),
            pinned_sources: None,
            acts: None,
            assumes: vec![],
            input_class: vec![],
            server_claim,
            attack: "[]".to_owned(),
            recipe_digest: "ab".to_owned(),
            recipe: "00".to_owned(),
        }))
    }

    fn parked_row(sink: &str) -> Row {
        Row::Parked(Box::new(ParkedRow {
            partition: "https://a.test".to_owned(),
            search: Search {
                sink: sink.to_owned(),
                source: "location.hash".to_owned(),
            },
            class: RecordClass::SinkFinding,
            searches: vec![],
        }))
    }

    /// Proven findings stand first, the ones that rest on a claim about the server after the others, and the searches
    /// that proved nothing under a heading that says it is no verdict.
    #[test]
    fn findings_stand_before_what_is_not_proven() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Findings));
        feed.upsert(parked_row("eval"));
        feed.upsert(finding_row(1, None, true));
        feed.upsert(finding_row(2, None, false));
        feed.upsert(api(3, "/a"));
        l.fold(&feed);
        let v = l.view(10, &feed, &[]);
        assert_eq!(v.rows.len(), 5, "{:?}", mains(&v));
        assert!(v.rows[0].main.ends_with("Proven (2)"));
        assert!(!v.rows[1].sub.contains("only if the server"));
        assert!(v.rows[2].sub.starts_with("only if the server"));
        assert!(v.rows[3].main.ends_with("Reached, not proven (1)"));
        assert!(v.rows[3].sub.contains("not mean"));
        assert_eq!(l.count(Section::Proven), (2, 2));
    }

    /// Rows sort by address, or in the order learned; a replaced row keeps its place in that order, and a removed one
    /// leaves the list.
    #[test]
    fn requests_sort_and_fold_from_the_feed() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Api));
        for (d, a) in [(1, "/c"), (2, "/a"), (3, "/b")] {
            feed.upsert(api(d, a));
        }
        assert!(l.fold(&feed));
        assert!(!l.fold(&feed), "an unchanged feed is no change");
        let shown = l.view(9, &feed, &[]);
        assert_eq!(mains(&shown)[1..], ["/a", "/b", "/c"]);
        l.act(PanelIntent::Sort, &shown).unwrap();
        feed.upsert(api(1, "/z"));
        feed.remove(&api(2, "/a").key());
        l.fold(&feed);
        assert_eq!(mains(&l.view(9, &feed, &[]))[1..], ["/z", "/b"]);
    }

    /// The filter reads a row's words and the engine's, and a section it empties has no heading; a folded section shows
    /// its heading alone.
    #[test]
    fn the_filter_and_the_folds() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Api));
        feed.upsert(api(1, "/users"));
        let Row::Api(mut post) = api(2, "/orders") else {
            unreachable!()
        };
        post.method = "POST".to_owned();
        post.credentials = vec![None];
        feed.upsert(Row::Api(post));
        l.fold(&feed);
        for (words, left) in [
            ("ORDERS post", &["/orders"][..]),
            ("credentials include", &["/users"]),
            ("nothing-like-it", &[]),
        ] {
            l.filter(&Words::of(words));
            let v = l.view(9, &feed, &[]);
            assert_eq!(mains(&v).get(1..).unwrap_or_default(), left, "{words}");
        }
        assert_eq!(l.view(9, &feed, &[]).total, 0);
        l.filter(&Words::default());
        let shown = l.view(9, &feed, &[]);
        l.act(PanelIntent::Row(0), &shown).unwrap();
        assert_eq!(l.view(9, &feed, &[]).total, 1);
        l.filter(&Words::of("users"));
        assert_eq!(
            l.view(9, &feed, &[]).total,
            2,
            "a filter looks into a folded section"
        );
        l.filter(&Words::default());
        assert_eq!(l.view(9, &feed, &[]).total, 1, "which stays folded");
    }

    /// What the page itself sent stands beside the solver's requests with its own words, the documents and the files it
    /// loaded each under a folded heading, and its copy is the request as it was sent.
    #[test]
    fn what_the_page_sent() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Api));
        let sent = |kind: RequestKind, path: &str| {
            let value = |text: &str| Example {
                text: text.to_owned(),
                provenance: Provenance::Observed,
            };
            Row::Observed(Box::new(ObservedRow {
                key: GroupKey {
                    origin: "https://a.test".to_owned(),
                    method: "GET".to_owned(),
                    template: vec![Part::Literal(path.to_owned())],
                    operation: None,
                },
                group: None,
                split: vec![],
                kind,
                exchanges: 3,
                requests: vec![ObservedRequest {
                    kind,
                    exchanges: 3,
                    destination: String::new(),
                    redirected: false,
                    requester: Some(("https://a.test/x".to_owned(), "https://a.test".to_owned())),
                    address: format!("https://a.test/{path}"),
                    params: vec![Param {
                        name: "q".to_owned(),
                        location: "query".to_owned(),
                        value_class: "concrete".to_owned(),
                        examples: vec![value("b%20c"), value("a")],
                        domain: Domain::default(),
                    }],
                    headers: vec![("x-key".to_owned(), "k1".to_owned())],
                    body: None,
                    credentialed: true,
                    cookies: vec!["session".to_owned()],
                    outcome: Outcome::Answered {
                        status: 200,
                        from_cache: false,
                        mime: "application/json".to_owned(),
                    },
                }],
            }))
        };
        feed.upsert(api(1, "/orders"));
        feed.upsert(sent(RequestKind::Call, "orders"));
        feed.upsert(sent(RequestKind::Page, "home"));
        feed.upsert(sent(RequestKind::Asset, "app.js"));
        l.fold(&feed);
        let shown = l.view(9, &feed, &[]);
        assert_eq!(
            mains(&shown)[1..],
            [
                "/orders",
                "/orders?q=b%20c",
                "\u{25b8} Pages (1)",
                "\u{25b8} Files (1)"
            ]
        );
        assert_eq!(
            shown.rows[2].sub,
            "sent by this page \u{B7} 3 times \u{B7} answered 200"
        );
        assert_eq!(l.count(Section::Requests), (2, 2));
        l.act(PanelIntent::Row(2), &shown).unwrap();
        let d = l.view(99, &feed, &[]).detail.expect("the detail is shown");
        assert_eq!(
            (d.title.as_str(), d.send),
            ("GET /orders?q=b%20c", Some("Send\u{2026}"))
        );
        let has = |label: &str, value: &str| {
            let line = d.lines.iter().find(|l| l.label == label);
            assert_eq!(line.map(|l| l.value.as_str()), Some(value), "{label}");
        };
        has("GET", "https://a.test/orders?q=b%20c");
        has("q", "a");
        has("status", "200");
        has("cookies", "session");
        let copied = record_detail::copy(&sent(RequestKind::Call, "orders"), CopyForm::Curl);
        assert_eq!(
            copied.as_deref(),
            Some("curl --globoff 'https://a.test/orders?q=b%20c' \\\n  -H 'x-key: k1'")
        );
    }

    /// What names no endpoint, a page, a file or an address no run worked out, stands under a folded heading of its own and
    /// out of the count of requests; a filter looks into it, and what is folded while it is set is forgotten with it.
    #[test]
    fn what_names_no_endpoint_is_folded() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Api));
        for (d, address, kind) in [
            (1, "/orders", RequestKind::Call),
            (2, "/home", RequestKind::Page),
            (3, "/app.js", RequestKind::Asset),
            (4, "/logo.png", RequestKind::Asset),
            (5, "/of/it", RequestKind::Undetermined),
        ] {
            let Row::Api(mut a) = api(d, address) else {
                unreachable!()
            };
            a.kind = kind;
            feed.upsert(Row::Api(a));
        }
        l.fold(&feed);
        let shown = l.view(9, &feed, &[]);
        assert_eq!(
            mains(&shown),
            [
                "\u{25be} Requests (1)",
                "/orders",
                "\u{25b8} Pages (1)",
                "\u{25b8} Address unknown (1)",
                "\u{25b8} Files (2)"
            ]
        );
        assert_eq!(l.count(Section::Requests), (1, 1));
        l.act(PanelIntent::Row(4), &shown).unwrap();
        assert_eq!(l.view(9, &feed, &[]).total, 7);
        l.filter(&Words::of("home"));
        let shown = l.view(9, &feed, &[]);
        assert_eq!(mains(&shown), ["\u{25be} Pages (1)", "/home"]);
        l.act(PanelIntent::Row(0), &shown).unwrap();
        assert_eq!(l.view(9, &feed, &[]).total, 1);
        l.filter(&Words::default());
        assert_eq!(l.view(9, &feed, &[]).total, 7);
        l.filter(&Words::of("home"));
        assert_eq!(l.view(9, &feed, &[]).total, 2);
    }

    /// A window onto a list is the rows it stands over, and what a section's rows all say follows the filter and the feed.
    #[test]
    fn a_window_is_the_rows_it_stands_over() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Findings));
        for d in 0..20 {
            feed.upsert(finding_row(d, None, d >= 10));
            feed.upsert(parked_row(&format!("sink{d}")));
        }
        l.fold(&feed);
        for folded in [false, true] {
            l.first = 0;
            let whole = l.view(99, &feed, &[]).rows;
            assert_eq!(whole.len(), l.total());
            for first in 0..whole.len() {
                l.first = first;
                let shown = l.view(7, &feed, &[]).rows;
                assert_eq!(shown, whole[first..whole.len().min(first + 7)], "{first}");
            }
            if !folded {
                l.folded[0].insert(Section::Proven);
            }
        }
        l.folded[0].clear();
        l.first = 0;
        let sub = |l: &RecordList, k: usize| l.view(99, &feed, &[]).rows[k].sub.clone();
        let link = "through innerHTML \u{B7} proven in several steps";
        assert_eq!(sub(&l, 0), format!("each {link}"));
        assert_eq!(sub(&l, 1), "");
        l.filter(&Words::of("server"));
        assert!(sub(&l, 0).starts_with("each only if the server"));
        l.filter(&Words::default());
        for d in 1..20 {
            feed.remove(&finding_row(d, None, false).key());
        }
        l.fold(&feed);
        assert_eq!(l.count(Section::Proven), (1, 1));
        assert_eq!(
            l.view(99, &feed, &[]).rows[1].sub,
            link,
            "one row says its own"
        );
    }

    /// What the panel did not offer is refused, and the pager moves by what it showed.
    #[test]
    fn intents_against_what_was_shown() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Api));
        for (d, a) in [(1, "/c"), (2, "/a"), (3, "/b")] {
            feed.upsert(api(d, a));
        }
        l.fold(&feed);
        let shown = l.view(2, &feed, &[]);
        assert!(moved(&shown, 2, -2).is_none());
        assert!(
            l.act(PanelIntent::Row(2), &shown).is_err(),
            "slot 2 showed nothing"
        );
        assert!(l.act(PanelIntent::List, &shown).is_err());
        assert!(l.act(PanelIntent::Send, &shown).is_err());
        l.show_from(moved(&shown, 2, 9).expect("rows stand below"));
        let shown = l.view(2, &feed, &[]);
        assert_eq!(
            (mains(&shown), shown.first, shown.total),
            (vec!["/b", "/c"], 2, 4)
        );
        assert!(moved(&shown, 2, 2).is_none());
    }

    /// A slot opens its record's detail in place of the list; the engine's record opens below it, the detail pages,
    /// refuses the list's intents, says when its record has gone, and goes back to the list with the record still selected.
    #[test]
    fn a_records_detail() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Api));
        feed.upsert(api(1, "/s"));
        l.fold(&feed);
        let shown = l.view(2, &feed, &[]);
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = l.view(2, &feed, &[]);
        let d = shown.detail.clone().expect("the detail is shown");
        assert_eq!((d.title.as_str(), d.first, d.gone), ("GET /s", 0, false));
        let last = l.view(40, &feed, &[]).detail.unwrap().lines.len() - 1;
        let whole = l.view(40, &feed, &[]);
        assert!(
            whole.detail.as_ref().unwrap().lines[last]
                .label
                .contains("Engine record")
        );
        l.act(PanelIntent::Line(last), &whole).unwrap();
        let shown = l.view(2, &feed, &[]);
        let d = shown.detail.clone().expect("the detail is shown");
        assert!(d.total > d.lines.len(), "the small area pages the detail");
        assert!(l.act(PanelIntent::Sort, &shown).is_err());
        assert!(moved(&shown, 2, -1).is_none());
        l.show_from(moved(&shown, 2, 1).expect("lines stand below"));
        assert_eq!(l.view(2, &feed, &[]).detail.unwrap().first, 1);
        feed.remove(&api(1, "/s").key());
        l.fold(&feed);
        let shown = l.view(2, &feed, &[]);
        assert!(shown.detail.as_ref().unwrap().gone);
        l.act(PanelIntent::List, &shown).unwrap();
        assert_eq!(l.view(2, &feed, &[]).detail, None);
    }

    /// A request finding says where the request goes and what chose it.
    #[test]
    fn a_request_finding_lists_its_request() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Findings));
        let left = LeftRequest {
            method: "POST".to_owned(),
            url: "https://attacker.test/x".to_owned(),
            address_class: "concrete".to_owned(),
            destination: String::new(),
            destination_signal: "value",
            credentials: "include".to_owned(),
            url_authority: UrlAuthority::Found("token".to_owned()),
        };
        feed.upsert(finding_row(1, Some(left), false));
        l.fold(&feed);
        let row = &l.view(10, &feed, &[]).rows[1];
        assert!(row.main.contains("the text after # in the page's address"));
        assert!(row.sub.starts_with("POST https://attacker.test/x"));
    }
}
