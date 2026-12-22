//! The solver panel's Surface list as the zone keeps it: the record store's record rows (API, entry-point and
//! finding rows) folded from its feed as they land, grouped by CLAUDE.md's four record classes, filtered by the
//! class, the computed facts the person turned on and the facets' values they chose, sorted by the column they
//! chose, and shown from a scroll offset the zone owns. The list holds only the rows the filters pass, ordered,
//! and is updated per change, as is each facet value's count of records, so a fold costs the changes and a view
//! the rows before the offset plus the slots, never a sort of the whole list. The value picker shows the facets'
//! values in place of the records. A selected record's detail is read from the feed's row at each view, so it
//! shows the record as it stands.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use apiclient_view::identity::Identity;
use apiclient_view::surface::{
    ApiRow, Change, EntryRow, Feed, FindingRow, InputClass, Performer, Provenance, RecordClass,
    Row, RowKey, Verification,
};
use apiclient_zone::record_store::RecordStore;

use apiclient_window::clipboard;

use crate::panel_document::{
    self, CLASSES, Detail, FACTS, Facet, Fact, PanelIntent, PanelState, RowRef, RowView, SORTS,
    Sort, Tab, facet_words,
};
use crate::person_send::Speaker;
use crate::record_detail::{self, Act, COPY_FORMS, CopyForm, Lines, ProofRun};
use crate::send_form::{SendForm, SendView};

type Key = (String, Identity);

/// A sort column's value of one record.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Value {
    Text(String),
    Number(u64),
}

/// A sort value in the chosen direction; one list holds one direction only.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Directed {
    Ascending(Value),
    Descending(Reverse<Value>),
}

/// A record's place in the list: its class's position in CLAUDE.md's order, whether it rests on a claim about the
/// server, its sort value, and the record.
type Place = (usize, bool, Directed, Key);

/// What the list knows of one record.
#[derive(Debug)]
struct Record {
    class: RecordClass,
    view: RowView,
    /// The order the product learned it in, from the fold's first sight of it.
    learned: u64,
    /// Per fact in FACTS' order, whether it holds.
    facts: [bool; 5],
    /// The strongest minimal input class it needs of its attacker sources: 0 for none needed, 1 to 4 from any
    /// to exact, 5 where no flow stated one.
    input: u64,
    /// The best verification a sighting reached: 0 fire-verified, 1 a candidate, 2 no candidate, 3 no flow stood
    /// at any sighting.
    verification: u64,
    /// A finding whose attack holds only where the server sends this page at another path, which follows every one of
    /// its class that states no such claim.
    server_claim: bool,
    /// Each facet value it holds, once.
    facets: BTreeSet<(Facet, String)>,
}

/// Where a pager moved the view it showed: the list's first row, or the detail's first line.
pub enum Paged {
    List(usize),
    Detail(usize),
}

/// The pager `intent` on the panel that showed `seen` in `slots` slots, over a list of `len` rows now: the
/// view it showed moved by a page, refused where the shown state disabled that pager.
pub fn page(
    intent: PanelIntent,
    seen: &PanelState,
    slots: usize,
    len: usize,
) -> Result<Paged, String> {
    let up = match intent {
        PanelIntent::PageUp => true,
        PanelIntent::PageDown => false,
        i => unreachable!("{i:?} is no pager"),
    };
    let (first, shown, total, n) = match &seen.detail {
        Some(d) => (
            d.first,
            d.lines.len(),
            d.total,
            panel_document::lines(slots),
        ),
        None => (seen.first, seen.rows.len(), seen.total, slots),
    };
    if up && first == 0 {
        return Err("the view showed its first row".to_owned());
    }
    if !up && first + shown >= total {
        return Err("the view showed its last row".to_owned());
    }
    let moved = if up {
        first - first.min(n)
    } else {
        first + shown
    };
    Ok(match seen.detail {
        Some(_) => Paged::Detail(moved),
        None => Paged::List(moved.min(len.saturating_sub(1))),
    })
}

#[derive(Debug)]
pub struct SurfaceList {
    /// The feed revision folded.
    seen: u64,
    learned: u64,
    records: HashMap<Key, Record>,
    /// Per class, how many records the store holds.
    counts: [usize; 4],
    classes: [bool; 4],
    facts: [bool; 5],
    sort: Sort,
    descending: bool,
    /// The records the filters pass, in list order.
    list: BTreeSet<Place>,
    /// Each facet value some record holds, with how many hold it.
    values: BTreeMap<(Facet, String), usize>,
    /// The values the person chose per facet: a record passes when, for each facet here, it holds one of them.
    chosen: BTreeMap<Facet, BTreeSet<String>>,
    /// Whether the value picker is shown in place of the records, and its first row in view.
    picker: bool,
    picker_first: usize,
    first: usize,
    selected: Option<Key>,
    /// Whether the selected record's detail is shown in place of the list, and its first line in view.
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
    proof: Option<(Key, ProofRun)>,
}

impl Default for SurfaceList {
    fn default() -> SurfaceList {
        SurfaceList {
            seen: 0,
            learned: 0,
            records: HashMap::new(),
            counts: [0; 4],
            classes: [true; 4],
            facts: [false; 5],
            sort: Sort::Learned,
            descending: false,
            list: BTreeSet::new(),
            values: BTreeMap::new(),
            chosen: BTreeMap::new(),
            picker: false,
            picker_first: 0,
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
}

fn class_index(c: RecordClass) -> usize {
    CLASSES
        .iter()
        .position(|(k, _, _)| *k == c)
        .expect("CLASSES lists every record class")
}

fn fact_index(f: Fact) -> usize {
    FACTS
        .iter()
        .position(|(k, _, _)| *k == f)
        .expect("FACTS lists every fact")
}

fn provenance(p: Provenance) -> &'static str {
    match p {
        Provenance::Observed => "observed",
        Provenance::Derived => "derived",
        Provenance::Forced => "forced",
    }
}

fn input_word(c: InputClass) -> &'static str {
    match c {
        InputClass::Any => "any",
        InputClass::Type => "type",
        InputClass::Domain => "domain",
        InputClass::Exact => "exact",
    }
}

fn input_rank(c: InputClass) -> u64 {
    match c {
        InputClass::Any => 1,
        InputClass::Type => 2,
        InputClass::Domain => 3,
        InputClass::Exact => 4,
    }
}

/// The kinds of the acts a JSON `acts` array (solver/act_list.h) states; none where the text is not one.
fn act_kinds(json: &str) -> Vec<String> {
    match serde_json::from_str::<serde_json::Value>(json) {
        Ok(serde_json::Value::Array(acts)) => acts
            .iter()
            .filter_map(|a| a.get("kind").and_then(|k| k.as_str()).map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

/// The input facet's value for the strongest class `rank` (input_rank's scale, 0 for none needed).
fn input_value(rank: u64) -> &'static str {
    ["none needed", "any", "type", "domain", "exact"][rank as usize]
}

/// Unique values in first-seen order.
fn unique(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for i in items {
        if !v.contains(&i) {
            v.push(i);
        }
    }
    v
}

fn api(a: &ApiRow) -> Record {
    let verification = a
        .witnesses
        .iter()
        .flatten()
        .map(|w| match w.verification {
            Verification::Verified => 0,
            Verification::Candidate => 1,
            Verification::NoCandidate => 2,
        })
        .min()
        .unwrap_or(3);
    let credentialed = a
        .credentials
        .iter()
        .any(|c| c.as_deref() == Some("include"));
    let victim = a.attacker.as_ref().is_some_and(|r| r.victim_act);
    // Every minimal assumption set non-empty: no way to the record rests on observed state alone.
    let assumes = a
        .assumes
        .as_ref()
        .is_some_and(|sets| !sets.is_empty() && sets.iter().all(|s| !s.is_empty()));
    let mut facts = vec![provenance(a.provenance).to_owned()];
    if a.driven {
        facts.push("orphan drive".to_owned());
    }
    if let Some(r) = &a.attacker {
        let roots = unique(
            r.address
                .iter()
                .cloned()
                .chain(r.headers.iter().map(|(_, root)| root.clone()))
                .chain(r.body.iter().cloned()),
        );
        facts.push(format!("rooted by {}", roots.join(", ")));
    }
    match &a.input_class {
        None => {}
        Some(s) if s.is_empty() => facts.push("no attacker input".to_owned()),
        Some(s) => facts.extend(
            s.iter()
                .map(|i| format!("{}: {}", i.source, input_word(i.class))),
        ),
    }
    let modes = unique(a.credentials.iter().flatten().cloned());
    if !modes.is_empty() {
        facts.push(format!("credentials {}", modes.join("/")));
    }
    if let apiclient_view::surface::UrlAuthority::Found(m) = &a.url_authority {
        facts.push(format!("authority in URL: {m}"));
    }
    if assumes {
        facts.push("assumes state".to_owned());
    }
    facts.push(
        ["fire-verified", "candidate", "no candidate", "unverified"][verification as usize]
            .to_owned(),
    );
    let input = a.input_class.as_ref().map_or(5, |s| {
        s.iter().map(|i| input_rank(i.class)).max().unwrap_or(0)
    });
    let mut facets = BTreeSet::from([(Facet::Method, a.method.clone())]);
    if let Some(r) = &a.attacker {
        let roots = r
            .address
            .iter()
            .chain(r.headers.iter().map(|(_, root)| root));
        facets.extend(roots.chain(&r.body).map(|x| (Facet::Source, x.clone())));
    }
    for i in a.input_class.iter().flatten() {
        facets.insert((Facet::Source, i.source.clone()));
    }
    if input < 5 {
        facets.insert((Facet::Input, input_value(input).to_owned()));
    }
    facets.extend(
        a.destinations
            .iter()
            .map(|d| (Facet::SameOrigin, d.clone())),
    );
    facets.extend(a.credentials.iter().map(|c| {
        (
            Facet::Credentials,
            c.clone().unwrap_or_else(|| "unstated".to_owned()),
        )
    }));
    if let apiclient_view::surface::UrlAuthority::Found(m) = &a.url_authority {
        facets.insert((Facet::Authority, m.clone()));
    }
    for w in a.witnesses.iter().flatten() {
        let kinds = w.acts.as_deref().map(act_kinds).unwrap_or_default();
        facets.extend(kinds.into_iter().map(|k| (Facet::Act, k)));
    }
    Record {
        class: a.class,
        view: RowView {
            key: RowRef::Record(a.partition.clone(), a.identity),
            tag: panel_document::tag(a.class),
            tag_class: panel_document::class_word(a.class),
            origin: a.partition.clone(),
            method: a.method.clone(),
            address: a.address.clone(),
            facts: facts.join(" \u{B7} "),
            chosen: false,
        },
        learned: 0,
        facts: [verification == 0, credentialed, a.driven, victim, assumes],
        input,
        verification,
        server_claim: false,
        facets,
    }
}

fn entry(e: &EntryRow) -> Record {
    let victim = e.by == Performer::Victim;
    let mut facts = vec![if victim { "by victim" } else { "by attacker" }.to_owned()];
    if let Some(r) = &e.route {
        facts.push(format!("route {r}"));
    }
    if let Some(h) = &e.handler {
        facts.push(format!("handler {h}"));
    }
    facts.extend(e.sources.iter().map(|s| match &s.value {
        apiclient_view::surface::EntryValue::Js(types) => {
            format!("{}: {}", s.name, types.join("|"))
        }
        apiclient_view::surface::EntryValue::Bytes => format!("{}: bytes", s.name),
    }));
    // The weakest path's need: each path needs its strongest class, and the entry point the least of those.
    let input = e
        .paths
        .iter()
        .map(|p| p.classes.iter().map(|c| input_rank(*c)).max().unwrap_or(0))
        .min()
        .unwrap_or(5);
    let mut facets = BTreeSet::from([(Facet::Act, e.act.clone())]);
    facets.extend(e.sources.iter().map(|s| (Facet::Source, s.name.clone())));
    facets.extend(e.route.iter().map(|r| (Facet::Route, r.clone())));
    if input < 5 {
        facets.insert((Facet::Input, input_value(input).to_owned()));
    }
    Record {
        class: e.class,
        view: RowView {
            key: RowRef::Record(e.partition.clone(), e.identity),
            tag: panel_document::tag(e.class),
            tag_class: panel_document::class_word(e.class),
            origin: e.partition.clone(),
            method: e.act.clone(),
            address: format!("{} at {}", e.event_type, e.target),
            facts: facts.join(" \u{B7} "),
            chosen: false,
        },
        learned: 0,
        facts: [false, false, false, victim, false],
        input,
        verification: 3,
        server_claim: false,
        facets,
    }
}

fn finding(f: &FindingRow) -> Record {
    // What a finding holds on is the first thing its row says.
    let mut facts = if f.server_claim {
        vec!["only if the server sends this page there".to_owned()]
    } else {
        vec!["fire-verified".to_owned()]
    };
    facts.extend([
        format!("source {}", f.source),
        format!("fires on {}", f.fires_on),
    ]);
    let mut facets = BTreeSet::from([
        (Facet::Source, f.source.clone()),
        (Facet::Sink, f.sink.clone()),
    ]);
    // A request finding is listed as the request that left, with its egress signals as facts and facets.
    let (method, address) = match &f.request {
        Some(r) => {
            facts.push(format!("credentials {}", r.credentials));
            facets.extend([
                (Facet::Method, r.method.clone()),
                (Facet::Destination, r.destination_signal.to_owned()),
                (Facet::Credentials, r.credentials.clone()),
            ]);
            if let apiclient_view::surface::UrlAuthority::Found(m) = &r.url_authority {
                facts.push(format!("authority in URL: {m}"));
                facets.insert((Facet::Authority, m.clone()));
            }
            (r.method.clone(), r.url.clone())
        }
        None => ("sink".to_owned(), f.sink.clone()),
    };
    if let Some(p) = &f.delivery.precondition {
        facts.push(format!("precondition {p}"));
    }
    facts.extend(
        f.input_class
            .iter()
            .map(|i| format!("{}: {}", i.source, input_word(i.class))),
    );
    if !f.assumes.is_empty() {
        facts.push("assumes state".to_owned());
    }
    let input = f
        .input_class
        .iter()
        .map(|i| input_rank(i.class))
        .max()
        .unwrap_or(0);
    facets.insert((Facet::Input, input_value(input).to_owned()));
    facets.extend(
        f.input_class
            .iter()
            .map(|i| (Facet::Source, i.source.clone())),
    );
    let routes = f.delivery.message_routes.iter().flatten();
    facets.extend(routes.map(|r| (Facet::Route, r.clone())));
    let kinds = f.acts.as_deref().map(act_kinds).unwrap_or_default();
    facets.extend(kinds.into_iter().map(|k| (Facet::Act, k)));
    let credentialed = f
        .request
        .as_ref()
        .is_some_and(|r| r.credentials == "include");
    Record {
        class: f.class,
        view: RowView {
            key: RowRef::Record(f.partition.clone(), f.identity),
            tag: panel_document::tag(f.class),
            tag_class: panel_document::class_word(f.class),
            origin: f.partition.clone(),
            method,
            address,
            facts: facts.join(" \u{B7} "),
            chosen: false,
        },
        learned: 0,
        facts: [
            !f.server_claim,
            credentialed,
            false,
            f.acts.is_some(),
            !f.assumes.is_empty(),
        ],
        input,
        verification: u64::from(f.server_claim),
        server_claim: f.server_claim,
        facets,
    }
}

impl SurfaceList {
    /// The record's place under the current sort.
    fn place(&self, key: &Key, r: &Record) -> Place {
        let value = match self.sort {
            Sort::Learned => Value::Number(r.learned),
            Sort::Address => Value::Text(r.view.address.clone()),
            Sort::Method => Value::Text(r.view.method.clone()),
            Sort::Origin => Value::Text(r.view.origin.clone()),
            Sort::Input => Value::Number(r.input),
            Sort::Verification => Value::Number(r.verification),
        };
        let directed = if self.descending {
            Directed::Descending(Reverse(value))
        } else {
            Directed::Ascending(value)
        };
        (class_index(r.class), r.server_claim, directed, key.clone())
    }

    fn passes(&self, r: &Record) -> bool {
        self.classes[class_index(r.class)]
            && self
                .facts
                .iter()
                .zip(r.facts)
                .all(|(on, holds)| !on || holds)
            && self
                .chosen
                .iter()
                .all(|(f, values)| values.iter().any(|v| r.facets.contains(&(*f, v.clone()))))
    }

    /// The record of `key` out of the list and the counts.
    fn take(&mut self, key: &Key) -> Option<Record> {
        let r = self.records.remove(key)?;
        let place = self.place(key, &r);
        self.list.remove(&place);
        self.counts[class_index(r.class)] -= 1;
        for v in &r.facets {
            let n = self
                .values
                .get_mut(v)
                .expect("a record's facet value is counted");
            *n -= 1;
            if *n == 0 {
                self.values.remove(v);
            }
        }
        Some(r)
    }

    fn put(&mut self, key: Key, r: Record) {
        self.counts[class_index(r.class)] += 1;
        for v in &r.facets {
            *self.values.entry(v.clone()).or_insert(0) += 1;
        }
        if self.passes(&r) {
            let place = self.place(&key, &r);
            self.list.insert(place);
        }
        self.records.insert(key, r);
    }

    /// The list rebuilt from the records, after the filters or the sort changed; the view returns to the top.
    fn rebuild(&mut self) {
        self.list = self
            .records
            .iter()
            .filter(|(_, r)| self.passes(r))
            .map(|(k, r)| self.place(k, r))
            .collect();
        self.first = 0;
    }

    /// The feed's changes since the last fold folded in; whether any reached the list.
    pub fn fold(&mut self, feed: &Feed) -> bool {
        if feed.revision() == self.seen {
            return false;
        }
        let mut any = false;
        for change in feed.changes_since(self.seen) {
            let (key, record) = match &change {
                Change::Upsert(Row::Api(a)) => ((a.partition.clone(), a.identity), Some(api(a))),
                Change::Upsert(Row::Entry(e)) => {
                    ((e.partition.clone(), e.identity), Some(entry(e)))
                }
                Change::Upsert(Row::Finding(f)) => {
                    ((f.partition.clone(), f.identity), Some(finding(f)))
                }
                Change::Removed(RowKey::Record(p, i)) => ((p.clone(), *i), None),
                Change::Upsert(
                    Row::Gap(_) | Row::Parked(_) | Row::Passive(_) | Row::Refused(_),
                )
                | Change::Removed(
                    RowKey::Gap(..) | RowKey::Parked(..) | RowKey::Passive(_) | RowKey::Refused(_),
                ) => {
                    continue;
                }
            };
            any = true;
            let old = self.take(&key);
            match record {
                Some(mut r) => {
                    r.learned = match old {
                        Some(o) => o.learned,
                        None => {
                            self.learned += 1;
                            self.learned
                        }
                    };
                    self.put(key, r);
                }
                // A removed record's detail stays open, saying it has gone, until the person leaves it.
                None if self.selected.as_ref() == Some(&key) && !self.detail => {
                    self.selected = None
                }
                None => {}
            }
        }
        self.seen = feed.revision();
        // A shrinking list keeps its last page in view.
        if self.first >= self.list.len() {
            self.first = self.list.len().saturating_sub(1);
        }
        if self.picker_first >= self.values.len() {
            self.picker_first = self.values.len().saturating_sub(1);
        }
        any
    }

    /// The facets' values as the picker's rows, from its offset, each with how many records hold it.
    fn value_rows(&self, slots: usize) -> Vec<RowView> {
        self.values
            .iter()
            .skip(self.picker_first)
            .take(slots)
            .map(|((f, v), n)| {
                let (tag, label) = facet_words(*f);
                let chosen = self.chosen.get(f).is_some_and(|c| c.contains(v));
                RowView {
                    key: RowRef::Facet(*f, v.clone()),
                    tag,
                    tag_class: "facet",
                    origin: label.to_owned(),
                    method: String::new(),
                    address: v.clone(),
                    facts: format!(
                        "{n} record{}{}",
                        if *n == 1 { "" } else { "s" },
                        if chosen { " \u{B7} chosen" } else { "" }
                    ),
                    chosen,
                }
            })
            .collect()
    }

    /// How many records the store holds, and how many of them are findings.
    pub fn counts(&self) -> (usize, usize) {
        (
            self.counts.iter().sum(),
            self.counts[class_index(RecordClass::RequestFinding)]
                + self.counts[class_index(RecordClass::SinkFinding)],
        )
    }

    /// The selected record's detail from its row in `feed`, the window of it from its offset in `n` lines.
    fn detail(&self, feed: &Feed, n: usize, speakers: &[Speaker]) -> Option<Detail> {
        if !self.detail {
            return None;
        }
        let (p, i) = self
            .selected
            .as_ref()
            .expect("a detail is shown of the selected record");
        let row = feed.get(&RowKey::Record(p.clone(), *i));
        let lines = match &self.form {
            None => row
                .map(|r| record_detail::lines(r, self.engine_record, self.proof_of(p, *i)))
                .unwrap_or_default(),
            Some(form) => {
                let mut l = Lines::default();
                form.lines(&mut l, speakers);
                l.0
            }
        };
        // The list may not have folded the feed's latest change yet; the identity titles the detail meanwhile.
        let title = self.records.get(&(p.clone(), *i)).map_or_else(
            || i.to_string(),
            |r| format!("{} {}", r.view.method, r.view.address),
        );
        let title = match row {
            Some(Row::Finding(f)) => record_detail::finding_title(f),
            _ => title,
        };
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
            open: matches!(row, Some(Row::Finding(f)) if record_detail::opened_address(&f.attack).is_some() && record_detail::proof_marker(&f.poc).is_some()),
            said: self.said.clone(),
        })
    }

    /// The panel's state with `slots` row slots, a selected record's detail read from `feed`.
    pub fn view(&self, slots: usize, feed: &Feed, speakers: &[Speaker]) -> PanelState {
        let rows: Vec<RowView> = if self.picker {
            self.value_rows(slots)
        } else {
            self.list
                .iter()
                .skip(self.first)
                .take(slots)
                .map(|(_, _, _, k)| self.records[k].view.clone())
                .collect()
        };
        let selected = self
            .selected
            .as_ref()
            .filter(|_| !self.picker)
            .and_then(|(p, i)| {
                let key = RowRef::Record(p.clone(), *i);
                rows.iter().position(|v| v.key == key)
            });
        let mut classes = [(false, 0); 4];
        for (k, c) in classes.iter_mut().enumerate() {
            *c = (self.classes[k], self.counts[k]);
        }
        PanelState {
            tab: Tab::Surface,
            refused: 0,
            gaps: 0,
            parked: 0,
            classes,
            facts: self.facts,
            sort: self.sort,
            descending: self.descending,
            rows,
            selected,
            first: if self.picker {
                self.picker_first
            } else {
                self.first
            },
            total: if self.picker {
                self.values.len()
            } else {
                self.list.len()
            },
            detail: self.detail(feed, panel_document::lines(slots), speakers),
            picker: self.picker,
            chosen: self
                .chosen
                .iter()
                .map(|(f, vs)| (*f, vs.iter().cloned().collect()))
                .collect(),
        }
    }

    /// What became of the proof of finding (`p`, `i`), where it is the one the person opened last.
    fn proof_of(&self, p: &str, i: Identity) -> Option<ProofRun> {
        let (key, run) = self.proof.as_ref()?;
        (key.0 == p && key.1 == i).then_some(*run)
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
        let (p, i) = self
            .selected
            .as_ref()
            .filter(|_| std::mem::take(&mut self.open))?;
        match feed.get(&RowKey::Record(p.clone(), *i))? {
            Row::Finding(f) => {
                let marker = record_detail::proof_marker(&f.poc)?.to_owned();
                let address = record_detail::opened_address(&f.attack)?;
                self.proof = Some(((p.clone(), *i), ProofRun::Opening));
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
        let Some((p, i)) = self
            .selected
            .as_ref()
            .filter(|_| std::mem::take(&mut self.opening))
        else {
            return;
        };
        let key = RowKey::Record(p.clone(), *i);
        if let Some(Row::Api(a)) = store.feed().get(&key)
            && let Some(form) = SendForm::new(a)
        {
            self.form = Some(SendView::new(form, store.seen_in(&key).to_vec()));
            self.detail_first = 0;
        }
    }

    /// The copy the person asked for put on the clipboard, as the record stands in `feed`; whether there was one.
    pub fn copied(&mut self, feed: &Feed) -> bool {
        let (Some(form), Some((p, i))) = (self.copy.take(), &self.selected) else {
            return false;
        };
        let text = feed
            .get(&RowKey::Record(p.clone(), *i))
            .and_then(|row| record_detail::copy(row, form));
        self.said = match text.map(|t| clipboard::write_text(&t)) {
            Some(Ok(())) => "copied".to_owned(),
            Some(Err(why)) => format!("not copied: {why}"),
            None => "not copied: the record no longer holds it".to_owned(),
        };
        true
    }

    /// The person's `intent` on the panel that showed `seen` in `slots` slots, validated against it: a slot
    /// names the record it showed, and a pager acts only where the shown state enabled it, on the view it
    /// showed. A refusal says why.
    pub fn act(
        &mut self,
        intent: PanelIntent,
        seen: &PanelState,
        slots: usize,
    ) -> Result<(), String> {
        let list_shown = seen.detail.is_none() && !seen.picker;
        if !matches!(intent, PanelIntent::PageUp | PanelIntent::PageDown) {
            self.said.clear();
        }
        match intent {
            PanelIntent::Copy(form) => {
                if !seen
                    .detail
                    .as_ref()
                    .is_some_and(|d| d.copies.contains(&form))
                {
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
            PanelIntent::Row(k) if seen.picker => {
                let Some(RowRef::Facet(f, v)) = seen.rows.get(k).map(|r| &r.key) else {
                    return Err(format!("slot {k} showed no value"));
                };
                let chosen = self.chosen.entry(*f).or_default();
                if !chosen.remove(v) {
                    if !self.values.contains_key(&(*f, v.clone())) {
                        return Err(
                            "no record holds the value the slot showed any longer".to_owned()
                        );
                    }
                    chosen.insert(v.clone());
                }
                if chosen.is_empty() {
                    self.chosen.remove(f);
                }
                self.rebuild();
            }
            PanelIntent::List if seen.picker => self.picker = false,
            PanelIntent::Class(_)
            | PanelIntent::Fact(_)
            | PanelIntent::Sort(_)
            | PanelIntent::Row(_)
            | PanelIntent::Where
            | PanelIntent::WhereClear
                if !list_shown =>
            {
                return Err(
                    "the panel showed a detail or the value picker, not the list".to_owned(),
                );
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
            PanelIntent::Where => {
                self.picker = true;
                self.picker_first = 0;
            }
            PanelIntent::WhereClear if seen.chosen.is_empty() => {
                return Err("the panel showed no value filter".to_owned());
            }
            PanelIntent::WhereClear => {
                self.chosen.clear();
                self.rebuild();
            }
            PanelIntent::Grant => {
                return Err("a record's detail offers no grant".to_owned());
            }
            PanelIntent::Class(c) => {
                let k = class_index(c);
                self.classes[k] = !self.classes[k];
                self.rebuild();
            }
            PanelIntent::Fact(f) => {
                let k = fact_index(f);
                self.facts[k] = !self.facts[k];
                self.rebuild();
            }
            PanelIntent::Sort(s) => {
                debug_assert!(SORTS.iter().any(|(k, _, _)| *k == s));
                self.descending = s == self.sort && !self.descending;
                self.sort = s;
                self.rebuild();
            }
            PanelIntent::Row(k) => {
                let v = seen
                    .rows
                    .get(k)
                    .ok_or_else(|| format!("slot {k} showed no record"))?;
                let RowRef::Record(p, i) = &v.key else {
                    return Err(format!("slot {k} showed no record"));
                };
                let key = (p.clone(), *i);
                if !self.records.contains_key(&key) {
                    return Err("the record the slot showed is no longer in the store".to_owned());
                }
                self.selected = Some(key);
                self.detail = true;
                self.detail_first = 0;
            }
            PanelIntent::PageUp | PanelIntent::PageDown if seen.picker => {
                if let Paged::List(first) = page(intent, seen, slots, self.values.len())? {
                    self.picker_first = first;
                }
            }
            PanelIntent::PageUp | PanelIntent::PageDown => {
                match page(intent, seen, slots, self.list.len())? {
                    Paged::List(first) => self.first = first,
                    Paged::Detail(first) => self.detail_first = first,
                }
            }
            PanelIntent::Close | PanelIntent::Tab(_) => {
                unreachable!("the panel's close and tabs are the session's PanelView's to answer")
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::identity::Kind;
    use apiclient_view::surface::{
        AddressRoot, FindingDelivery, LeftRequest, UrlAuthority, Witness,
    };

    fn api(digest: u128, class: RecordClass, address: &str) -> Row {
        Row::Api(Box::new(ApiRow {
            partition: "https://a.test".to_owned(),
            identity: Identity {
                kind: Kind::Endpoint,
                digest,
            },
            class,
            method: "GET".to_owned(),
            address: address.to_owned(),
            address_spans: vec![],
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

    fn addresses(s: &PanelState) -> Vec<&str> {
        s.rows.iter().map(|r| r.address.as_str()).collect()
    }

    /// A finding row, a request finding where `request` states the request that left.
    fn finding_row(digest: u128, request: Option<LeftRequest>) -> Row {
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
            sink: if request.is_some() { "request" } else { "html" }.to_owned(),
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
            server_claim: false,
            attack: "[]".to_owned(),
            recipe_digest: "ab".to_owned(),
            recipe: "00".to_owned(),
        }))
    }

    /// A finding that rests on a claim about the server follows the ones that do not, whenever it was learned, and the
    /// fire-verified filter leaves it out.
    #[test]
    fn server_claims_follow() {
        let (mut feed, mut l) = (Feed::default(), SurfaceList::default());
        let claimed = |digest, sink: &str, claim| {
            let Row::Finding(mut f) = finding_row(digest, None) else {
                panic!("a finding row")
            };
            f.sink = sink.to_owned();
            f.server_claim = claim;
            Row::Finding(f)
        };
        feed.upsert(claimed(1, "path", true));
        feed.upsert(claimed(2, "hash", false));
        l.fold(&feed);
        let rows = l.view(10, &feed, &[]);
        assert_eq!(addresses(&rows), ["hash", "path"]);
        assert!(rows.rows[1].facts.starts_with("only if the server sends"));
    }

    /// Rows stream in grouped by class, learned order within each; a replaced row keeps its place, and a
    /// removed one leaves the list and the counts.
    #[test]
    fn rows_fold_from_the_feed() {
        let (mut feed, mut l) = (Feed::default(), SurfaceList::default());
        feed.upsert(api(1, RecordClass::SecurityApi, "/s"));
        feed.upsert(api(2, RecordClass::PlainApi, "/b"));
        feed.upsert(api(3, RecordClass::PlainApi, "/a"));
        assert!(l.fold(&feed));
        assert!(!l.fold(&feed), "an unchanged feed is no change");
        assert_eq!(addresses(&l.view(10, &feed, &[])), ["/b", "/a", "/s"]);
        assert_eq!(l.counts(), (3, 0));
        feed.upsert(api(2, RecordClass::PlainApi, "/z"));
        feed.remove(&api(3, RecordClass::PlainApi, "/a").key());
        l.fold(&feed);
        assert_eq!(addresses(&l.view(10, &feed, &[])), ["/z", "/s"]);
        assert_eq!(l.view(10, &feed, &[]).classes[0], (true, 1));
    }

    /// The person's filters and sort, validated against what the panel showed.
    #[test]
    fn intents_against_what_was_shown() {
        let (mut feed, mut l) = (Feed::default(), SurfaceList::default());
        for (d, a) in [(1, "/c"), (2, "/a"), (3, "/b")] {
            feed.upsert(api(d, RecordClass::PlainApi, a));
        }
        l.fold(&feed);
        let shown = l.view(2, &feed, &[]);
        assert_eq!(l.act(PanelIntent::Sort(Sort::Address), &shown, 2), Ok(()));
        assert_eq!(addresses(&l.view(3, &feed, &[])), ["/a", "/b", "/c"]);
        l.act(PanelIntent::Sort(Sort::Address), &shown, 2).unwrap();
        assert_eq!(addresses(&l.view(3, &feed, &[])), ["/c", "/b", "/a"]);
        let shown = l.view(2, &feed, &[]);
        assert!(l.act(PanelIntent::PageUp, &shown, 2).is_err());
        assert!(
            l.act(PanelIntent::Row(2), &shown, 2).is_err(),
            "slot 2 showed nothing"
        );
        assert!(l.act(PanelIntent::List, &shown, 2).is_err());
        l.act(PanelIntent::PageDown, &shown, 2).unwrap();
        let shown = l.view(2, &feed, &[]);
        assert_eq!((addresses(&shown), shown.first), (vec!["/a"], 2));
        assert!(l.act(PanelIntent::PageDown, &shown, 2).is_err());
        // The verified filter passes none: every witness is a candidate.
        l.act(PanelIntent::Fact(Fact::Verified), &shown, 2).unwrap();
        assert_eq!(l.view(2, &feed, &[]).total, 0);
        l.act(PanelIntent::Fact(Fact::Verified), &shown, 2).unwrap();
        l.act(PanelIntent::Fact(Fact::Credentialed), &shown, 2)
            .unwrap();
        assert_eq!(l.view(2, &feed, &[]).total, 3);
        l.act(PanelIntent::Class(RecordClass::PlainApi), &shown, 2)
            .unwrap();
        assert_eq!(l.view(2, &feed, &[]).total, 0);
    }

    /// The picker lists each facet value the records hold with its count; choosing values filters the list to
    /// the records holding one of them per facet, a value no record holds any longer cannot be chosen, and clear
    /// drops every choice.
    #[test]
    fn values_filter_the_list() {
        let (mut feed, mut l) = (Feed::default(), SurfaceList::default());
        feed.upsert(api(1, RecordClass::PlainApi, "/a"));
        let Row::Api(mut post) = api(2, RecordClass::PlainApi, "/b") else {
            unreachable!()
        };
        post.method = "POST".to_owned();
        post.credentials = vec![None];
        feed.upsert(Row::Api(post));
        l.fold(&feed);
        let shown = l.view(10, &feed, &[]);
        assert!(
            l.act(PanelIntent::WhereClear, &shown, 10).is_err(),
            "nothing was chosen"
        );
        l.act(PanelIntent::Where, &shown, 10).unwrap();
        let picked = l.view(10, &feed, &[]);
        let values: Vec<(&str, &str, &str)> = picked
            .rows
            .iter()
            .map(|r| (r.tag, r.address.as_str(), r.facts.as_str()))
            .collect();
        assert_eq!(
            values,
            [
                ("METH", "GET", "1 record"),
                ("METH", "POST", "1 record"),
                ("CRED", "include", "1 record"),
                ("CRED", "unstated", "1 record"),
            ]
        );
        assert!(l.act(PanelIntent::Sort(Sort::Method), &picked, 10).is_err());
        l.act(PanelIntent::Row(1), &picked, 10).unwrap();
        l.act(PanelIntent::Row(2), &picked, 10).unwrap();
        let both = l.view(10, &feed, &[]);
        assert!(both.rows[1].chosen && both.rows[2].chosen && !both.rows[0].chosen);
        l.act(PanelIntent::List, &both, 10).unwrap();
        let shown = l.view(10, &feed, &[]);
        assert_eq!(
            shown.chosen,
            [
                (Facet::Method, vec!["POST".to_owned()]),
                (Facet::Credentials, vec!["include".to_owned()])
            ]
        );
        assert_eq!(shown.total, 0, "no record is a credentialed POST");
        feed.remove(&api(2, RecordClass::PlainApi, "/b").key());
        l.fold(&feed);
        assert!(
            l.act(PanelIntent::Row(3), &picked, 10).is_err(),
            "no record states an unstated credentials mode now"
        );
        l.act(PanelIntent::WhereClear, &shown, 10).unwrap();
        assert_eq!(addresses(&l.view(10, &feed, &[])), ["/a"]);
    }

    /// A slot opens its record's detail in place of the list; the engine's record opens below it, the detail pages,
    /// refuses the list's intents, says when its record has gone, and goes back to the list with the record still selected.
    #[test]
    fn a_records_detail() {
        let (mut feed, mut l) = (Feed::default(), SurfaceList::default());
        feed.upsert(api(1, RecordClass::SecurityApi, "/s"));
        l.fold(&feed);
        let shown = l.view(1, &feed, &[]);
        l.act(PanelIntent::Row(0), &shown, 1).unwrap();
        let shown = l.view(1, &feed, &[]);
        let d = shown.detail.clone().expect("the detail is shown");
        assert_eq!((d.title.as_str(), d.first, d.gone), ("GET /s", 0, false));
        assert_eq!(d.total, d.lines.len(), "the engine's record is folded");
        let last = d.lines.len() - 1;
        assert!(d.lines[last].label.contains("Engine record"));
        l.act(PanelIntent::Line(last), &shown, 1).unwrap();
        let shown = l.view(1, &feed, &[]);
        let d = shown.detail.clone().expect("the detail is shown");
        assert!(d.total > d.lines.len(), "one slot's area pages the detail");
        let whole = l.view(40, &feed, &[]).detail.unwrap();
        assert!(
            whole
                .lines
                .iter()
                .any(|x| x.label == "verification" && x.value == "a candidate, not fired")
        );
        assert!(l.act(PanelIntent::Sort(Sort::Method), &shown, 1).is_err());
        assert!(l.act(PanelIntent::PageUp, &shown, 1).is_err());
        l.act(PanelIntent::PageDown, &shown, 1).unwrap();
        assert_eq!(l.view(1, &feed, &[]).detail.unwrap().first, d.lines.len());
        feed.remove(&api(1, RecordClass::SecurityApi, "/s").key());
        l.fold(&feed);
        let shown = l.view(1, &feed, &[]);
        assert!(shown.detail.as_ref().unwrap().gone);
        l.act(PanelIntent::List, &shown, 1).unwrap();
        assert_eq!(l.view(1, &feed, &[]).detail, None);
    }

    /// A request finding lists as the request that left, and its egress signals are facets and facts a filter
    /// reads: the picker holds its method, destination signal and credentials mode, and the credentialed filter
    /// passes it and no sink finding. A finding whose fired path assumed state passes the assumes filter.
    #[test]
    fn a_request_finding_lists_its_request() {
        let (mut feed, mut l) = (Feed::default(), SurfaceList::default());
        feed.upsert(finding_row(
            1,
            Some(LeftRequest {
                method: "POST".to_owned(),
                url: "https://attacker.test/x".to_owned(),
                address_class: "concrete".to_owned(),
                destination: String::new(),
                destination_signal: "value",
                credentials: "include".to_owned(),
                url_authority: UrlAuthority::Found("token".to_owned()),
            }),
        ));
        let Row::Finding(mut sink) = finding_row(2, None) else {
            unreachable!()
        };
        sink.assumes = vec![apiclient_view::surface::Assumption {
            kind: "absent-arm".to_owned(),
            name: "window.__x".to_owned(),
        }];
        feed.upsert(Row::Finding(sink));
        l.fold(&feed);
        let shown = l.view(10, &feed, &[]);
        let rows: Vec<(&str, &str)> = shown
            .rows
            .iter()
            .map(|r| (r.method.as_str(), r.address.as_str()))
            .collect();
        assert_eq!(
            rows,
            [("POST", "https://attacker.test/x"), ("sink", "html")]
        );
        assert!(shown.rows[0].facts.contains("credentials include"));
        assert!(shown.rows[0].facts.contains("authority in URL: token"));
        l.act(PanelIntent::Where, &shown, 10).unwrap();
        let picked = l.view(10, &feed, &[]);
        let values: Vec<(&str, &str)> = picked
            .rows
            .iter()
            .filter(|r| ["METH", "DEST", "CRED", "AUTH"].contains(&r.tag))
            .map(|r| (r.tag, r.address.as_str()))
            .collect();
        assert_eq!(
            values,
            [
                ("METH", "POST"),
                ("DEST", "value"),
                ("CRED", "include"),
                ("AUTH", "token")
            ]
        );
        l.act(PanelIntent::List, &picked, 10).unwrap();
        let shown = l.view(10, &feed, &[]);
        l.act(PanelIntent::Fact(Fact::Credentialed), &shown, 10)
            .unwrap();
        assert_eq!(
            addresses(&l.view(10, &feed, &[])),
            ["https://attacker.test/x"]
        );
        // The assumes-state filter passes the finding whose fired path assumed state, and only it.
        let shown = l.view(10, &feed, &[]);
        l.act(PanelIntent::Fact(Fact::Credentialed), &shown, 10)
            .unwrap();
        l.act(PanelIntent::Fact(Fact::Assumes), &shown, 10).unwrap();
        assert_eq!(addresses(&l.view(10, &feed, &[])), ["html"]);
    }
}
