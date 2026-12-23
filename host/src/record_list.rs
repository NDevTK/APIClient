//! The solver panel's Findings and API lists as the zone keeps them: the record store's rows of each folded from the feed
//! as they land, in sections a person can fold, passed through the text filter, sorted, and scrolled through a window of
//! row slots, with the selected row's detail (record_detail.rs) in the list's place. An unproven search stands under the
//! proven findings, in a section that says it is no verdict. The panel shows the rows the last view handed it; an intent
//! is validated against those rows, so a click names the row the person saw in its slot.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use apiclient_view::endpoint::{GroupKey, RequestKind};
use apiclient_view::surface::{Change, Feed, Row, RowKey};
use apiclient_zone::record_store::RecordStore;

use apiclient_window::clipboard;
use url::Url;

use crate::fetch::site_host;
use crate::panel_document::{
    self, Detail, Heading, PanelIntent, PanelState, Room, RowRef, RowTone, RowView, Section, Site,
    Sort, Tab,
};
use crate::person_send::Speaker;
use crate::record_detail::{self, Act, COPY_FORMS, CopyForm, DetailLine, Lines, ProofRun};
use crate::record_row::{self, Record};
use crate::send_form::{SendForm, SendView};
use crate::text_filter::Words;

/// A row's place in the list: its heading, whether it rests on a claim about the server, its sort value (its address where
/// that sorts, and the order the product learned it in), and the row.
type Place = (Heading, bool, (String, u64), RowKey);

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
    let last = match (&seen.detail, seen.last) {
        (None, Some(last)) => last,
        _ => total.saturating_sub(n),
    };
    let last = last.max(first);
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
    /// Whether the solver works, which an open search's row says.
    works: bool,
    records: HashMap<RowKey, Record>,
    /// The endpoints each record, and each address the page itself sent to, stands in: a batch is a request of several.
    grouped: HashMap<RowKey, BTreeSet<GroupKey>>,
    /// And the rows each endpoint holds.
    held: HashMap<GroupKey, Vec<RowKey>>,
    words: Words,
    /// Whether only what an attacker chooses a part of is listed.
    attacker: bool,
    sort: Sort,
    /// The rows the filter passes, in list order.
    list: BTreeSet<Place>,
    /// The host of the site the page the person sees is of, whose requests stand first; None before one was seen.
    page: Option<String>,
    /// The headings the person sees folded: while no filter is set, and while one is, which looks under every one.
    folded: [BTreeSet<Heading>; 2],
    /// Each heading that stood over a row.
    tallies: BTreeMap<Heading, Tally>,
    first: usize,
    selected: Option<RowKey>,
    /// The one of a selected endpoint's requests whose detail is shown.
    member: Option<RowKey>,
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
    /// The guessed part of an endpoint's address the person asked to split, or to put together again: the endpoint, the
    /// part's place in its path, and which.
    split: Option<(GroupKey, usize, bool)>,
    /// Whether the person asked for the shown finding's address to be opened.
    open: bool,
    /// The finding whose proof the person opened last, and what became of it.
    proof: Option<(RowKey, ProofRun)>,
}

/// The heading of all of `section`.
fn all_of(section: Section) -> Heading {
    let site = Site::Own;
    Heading { section, site }
}

/// The heading `h`, which holds `n` rows the filter passes, all of which say `common`.
fn heading(h: &Heading, n: usize, common: &[&str], folded: bool) -> RowView {
    let arrow = if folded { '\u{25b8}' } else { '\u{25be}' };
    let (name, sub) = panel_document::section_words(h.section);
    let (name, sub) = match &h.site {
        Site::Own => (name.to_owned(), sub),
        Site::Other(site) => (format!("{name} to {site}"), "another site than the page's"),
        Site::Unknown => (
            format!("{name} to an unknown server"),
            "no run worked out which",
        ),
    };
    RowView {
        key: RowRef::Section(h.clone()),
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
            works: true,
            records: HashMap::new(),
            grouped: HashMap::new(),
            held: HashMap::new(),
            words: Words::default(),
            attacker: false,
            sort: Sort::Address,
            list: BTreeSet::new(),
            // What names no endpoint, and what no attacker reaches, is a heading with its count until the person looks
            // into it.
            page: None,
            folded: [
                [
                    Section::Forced,
                    Section::Unreached,
                    Section::Pages,
                    Section::Undetermined,
                    Section::Assets,
                ]
                .map(all_of)
                .into(),
                BTreeSet::new(),
            ],
            tallies: BTreeMap::new(),
            first: 0,
            selected: None,
            member: None,
            detail: false,
            detail_first: 0,
            copy: None,
            said: String::new(),
            form: None,
            send: false,
            opening: false,
            engine_record: false,
            split: None,
            open: false,
            proof: None,
        }
    }

    /// The heading `r` stands under. The site its request goes to is decided by its registrable domain alone.
    fn heading_of(&self, key: &RowKey, r: &Record) -> Heading {
        let mut h = all_of(r.section);
        if let (Section::Requests, RowKey::Group(g) | RowKey::Observed(g)) = (r.section, key) {
            let to = Url::parse(&g.origin).ok();
            h.site = match to.as_ref().and_then(site_host) {
                None => Site::Unknown,
                Some(s) if self.page.as_deref() == Some(s) => Site::Own,
                Some(s) => Site::Other(s.to_owned()),
            };
        }
        h
    }

    /// The person sees the page at `url` now; whether that is of another site than the one before.
    pub fn on_page(&mut self, url: &str) -> bool {
        let url = Url::parse(url).ok();
        let site = url.as_ref().and_then(site_host).map(str::to_owned);
        if site == self.page {
            return false;
        }
        self.page = site;
        self.tallies.clear();
        for (key, r) in &self.records {
            let h = self.heading_of(key, r);
            self.tallies.entry(h).or_default().held += 1;
        }
        self.rebuild();
        true
    }

    /// The row's place under the current sort. A finding stands where it was learned.
    fn place(&self, key: &RowKey, r: &Record) -> Place {
        let by = if self.tab == Tab::Api && self.sort == Sort::Address {
            format!("{}\n{}", r.view.main, r.view.lead)
        } else {
            String::new()
        };
        let h = self.heading_of(key, r);
        (h, r.not_asked, (by, r.learned), key.clone())
    }

    /// Whether the person's filter and the attacker's one let `r` stand in the list.
    fn passes(&self, r: &Record) -> bool {
        self.words.pass(&r.text) && (!self.attacker || r.attacker)
    }

    /// The list rebuilt from the rows, after the filter or the sort changed; the view returns to the top.
    fn rebuild(&mut self) {
        self.list = self
            .records
            .iter()
            .filter(|(_, r)| self.passes(r))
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

    /// What the tab lists of `row` alone, None where another list does, or an endpoint's row says it.
    fn record(&self, row: &Row) -> Option<Record> {
        match (self.tab, row) {
            (Tab::Api, Row::Entry(e)) => Some(record_row::entry(e)),
            (Tab::Api, Row::Observed(o)) if o.group.is_none() => Some(record_row::observed(o)),
            (Tab::Findings, Row::Finding(f)) => Some(record_row::finding(f)),
            (Tab::Findings, Row::Parked(p)) => Some(record_row::parked(p, self.works)),
            _ => None,
        }
    }

    /// Endpoint `g` holds the rows `members` now, and none it held before.
    fn hold(&mut self, g: &GroupKey, members: Vec<RowKey>) {
        for m in self.held.remove(g).unwrap_or_default() {
            let of = self.grouped.get_mut(&m).expect("a held row is grouped");
            of.remove(g);
            if of.is_empty() {
                self.grouped.remove(&m);
            }
        }
        for m in &members {
            self.grouped.entry(m.clone()).or_default().insert(g.clone());
        }
        if !members.is_empty() {
            self.held.insert(g.clone(), members);
        }
    }

    /// Which endpoints each row stands in after `change`; the ones whose rows it reached.
    fn group(&mut self, change: &Change) -> BTreeSet<GroupKey> {
        match change {
            Change::Upsert(Row::Group(g)) => {
                let records = g.records.iter();
                let records = records.map(|(p, i)| RowKey::Record(p.clone(), *i));
                let sent = g.observed.iter().cloned().map(RowKey::Observed);
                self.hold(&g.key, records.chain(sent).collect());
                BTreeSet::from([g.key.clone()])
            }
            Change::Upsert(row) => self.grouped.get(&row.key()).cloned().unwrap_or_default(),
            Change::Removed(RowKey::Group(g)) => {
                self.hold(g, Vec::new());
                BTreeSet::new()
            }
            Change::Removed(_) => BTreeSet::new(),
        }
    }

    /// The feed's changes since the last fold folded in; whether any reached the list.
    pub fn fold(&mut self, feed: &Feed) -> bool {
        if feed.revision() == self.seen {
            return false;
        }
        let mut any = false;
        // The endpoints a change reached, each composed once from its rows as they stand now.
        let mut endpoints: BTreeSet<GroupKey> = BTreeSet::new();
        for change in feed.changes_since(self.seen) {
            if self.tab == Tab::Api {
                endpoints.extend(self.group(&change));
            }
            match &change {
                Change::Upsert(Row::Group(_)) => {}
                Change::Upsert(row) => any |= self.put(row.key(), self.record(row)),
                Change::Removed(key) => any |= self.put(key.clone(), None),
            }
        }
        for g in endpoints {
            let key = RowKey::Group(g);
            // One the store removed has no row, and its removal came as a change of its own.
            if let Some(Row::Group(g)) = feed.get(&key) {
                any |= self.put(key, Some(record_row::endpoint(g, feed)));
            }
        }
        // The request a person reads stays theirs where the zone groups it under another endpoint.
        let of = self.member.as_ref().and_then(|m| self.grouped.get(m));
        if let Some(of) = of
            && !matches!(&self.selected, Some(RowKey::Group(g)) if of.contains(g))
        {
            self.selected = of.first().cloned().map(RowKey::Group);
        }
        self.seen = feed.revision();
        // A shrinking list keeps its last page in view.
        self.first = self.first.min(self.total().saturating_sub(1));
        any
    }

    /// Whether the solver works now, once `feed` is folded; whether that changes what a row says.
    pub fn solver_works(&mut self, works: bool, feed: &Feed) -> bool {
        debug_assert_eq!(
            feed.revision(),
            self.seen,
            "a list reads its rows from a feed it folded"
        );
        if std::mem::replace(&mut self.works, works) == works {
            return false;
        }
        let of = |k: &&RowKey| matches!(k, RowKey::Parked(..));
        let parked: Vec<RowKey> = self.records.keys().filter(of).cloned().collect();
        let mut any = false;
        for key in parked {
            let row = feed.get(&key).and_then(|row| self.record(row));
            any |= self.put(key, row);
        }
        any
    }

    /// The row of `key` is `record` now, None for none; whether that is a change.
    fn put(&mut self, key: RowKey, record: Option<Record>) -> bool {
        let old = self.records.remove(&key);
        if let Some(o) = &old {
            let place = self.place(&key, o);
            let t = self.tallies.get_mut(&place.0);
            let t = t.expect("a held row is tallied");
            t.held -= 1;
            if self.list.remove(&place) {
                t.list(&o.said, false);
            }
        }
        let any = old.is_some() || record.is_some();
        match record {
            Some(mut r) => {
                r.learned = old.map_or_else(
                    || {
                        self.learned += 1;
                        self.learned
                    },
                    |o| o.learned,
                );
                let (place, passes) = (self.place(&key, &r), self.passes(&r));
                let t = self.tallies.entry(place.0.clone()).or_default();
                t.held += 1;
                if passes {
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
        any
    }

    /// The store's row the detail, a copy and a send are of: the selected one, or the shown one of its requests.
    fn shown(&self) -> Option<&RowKey> {
        self.member.as_ref().or(self.selected.as_ref())
    }

    /// How many rows of `s` the store holds, and how many of them the filter passes.
    pub fn count(&self, s: Section) -> (usize, usize) {
        let of = self.tallies.iter().filter(|(h, _)| h.section == s);
        of.fold((0, 0), |n, (_, t)| (n.0 + t.held, n.1 + t.passed))
    }

    /// The headings whose rows are not shown.
    fn folds(&self) -> &BTreeSet<Heading> {
        &self.folded[usize::from(!self.words.is_empty())]
    }

    /// Each heading a listed row stands under, in the list's order.
    fn headings(&self) -> impl Iterator<Item = (&Heading, &Tally)> {
        self.tallies.iter().filter(|(_, t)| t.passed > 0)
    }

    /// How many rows the list shows, each section's heading and the rows of those not folded.
    fn total(&self) -> usize {
        self.headings()
            .map(|(s, t)| {
                1 + if self.folds().contains(s) {
                    0
                } else {
                    t.passed
                }
            })
            .sum()
    }

    /// The rows in `slots` slots from the one at `first`.
    fn rows(&self, first: usize, slots: usize) -> Vec<RowView> {
        let mut rows = Vec::new();
        // The list's position of the section's heading.
        let mut at = 0;
        let mut places = self.list.iter().peekable();
        for (s, t) in self.headings() {
            let folded = self.folds().contains(s);
            let said = |p: &Place| &self.records[&p.3].said;
            let one = said(places.peek().expect("a section lists its rows"));
            let common = t.common(one);
            if at >= first && rows.len() < slots {
                rows.push(heading(s, t.passed, &common, folded));
            }
            // A step past a row that is not shown reads no record of it.
            let above = if folded {
                t.passed
            } else {
                first.saturating_sub(at + 1).min(t.passed)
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

    /// The other requests to the endpoint the request `shown` stands in, each a line that shows it.
    fn members(&self, shown: &RowKey, feed: &Feed, columns: usize) -> Vec<DetailLine> {
        let of = self.selected.as_ref().and_then(|k| self.records.get(k));
        let members = of.map_or(&[][..], |r| &r.members[..]);
        let mut l = Lines::new(columns);
        if let Some(at) = members.iter().position(|m| m == shown)
            && members.len() > 1
        {
            l.heading(&format!("Request {} of {} here", at + 1, members.len()));
            for (k, m) in members.iter().enumerate().filter(|(k, _)| *k != at) {
                let (by, row) = match feed.get(m) {
                    Some(Row::Api(a)) => ("the solver's", record_row::api(a)),
                    Some(Row::Observed(o)) => ("the page's", record_row::observed(o)),
                    _ => unreachable!("an endpoint's requests are records and what the page sent"),
                };
                let mut what = vec![row.view.main];
                what.extend(row.said.into_iter().filter(|s| s != "sent by this page"));
                l.link(by, &what.join(" \u{B7} "), Act::Member(k));
            }
        }
        l.0
    }

    /// The selected row's detail from `feed`, the window of it from its offset that `room` holds.
    fn detail(&self, feed: &Feed, room: Room, speakers: &[Speaker]) -> Option<Detail> {
        if !self.detail {
            return None;
        }
        let (n, columns) = (panel_document::lines(room.slots), room.columns);
        let key = self.shown().expect("a detail is shown of the selected row");
        let row = feed.get(key);
        let lines = match &self.form {
            None => {
                let mut l = self.members(key, feed, columns);
                let own = row.map(|r| {
                    let run = self.proof_of(key);
                    record_detail::lines(r, self.engine_record, run, self.works, columns)
                });
                l.extend(own.unwrap_or_default());
                let of = self.selected.as_ref().and_then(|k| feed.get(k));
                l.splice(
                    0..0,
                    of.map(|r| record_detail::guesses(r, columns))
                        .unwrap_or_default(),
                );
                l
            }
            Some(form) => {
                let mut l = Lines::new(columns);
                form.lines(&mut l, speakers);
                l.0
            }
        };
        let mut title = row.map_or_else(|| "It is gone".to_owned(), record_detail::title);
        if let Some(RowKey::Group(g) | RowKey::Observed(g)) = &self.selected
            && let Some(o) = &g.operation
        {
            title = format!("{title} {}", record_row::operation(o));
        }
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
                        .filter(|f| record_detail::copy(r, *f, speakers).is_some())
                        .collect()
                })
                .unwrap_or_default(),
            open: matches!(row, Some(Row::Finding(f)) if record_detail::proof_address(f).is_some()
                && record_detail::proof_marker(&f.poc).is_some()),
            said: self.said.clone(),
        })
    }

    /// The panel's state with `slots` row slots, a selected row's detail read from `feed`.
    pub fn view(&self, room: Room, feed: &Feed, speakers: &[Speaker]) -> PanelState {
        let mut rows = self.rows(self.first, room.slots);
        rows.truncate(room.holds(rows.iter()));
        let total = self.total();
        let tail = self.rows(total.saturating_sub(room.slots), room.slots);
        let last = total - room.holds(tail.iter().rev()).min(total);
        let selected = self.selected.as_ref().and_then(|key| {
            rows.iter()
                .position(|v| matches!(&v.key, RowRef::Row(k) if k == key))
        });
        PanelState {
            sort: (self.tab == Tab::Api).then_some(self.sort),
            attacker: (self.tab == Tab::Api).then_some(self.attacker),
            selected,
            first: self.first,
            total,
            last: Some(last),
            detail: self.detail(feed, room, speakers),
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
                let address = record_detail::proof_address(f)?;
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

    /// The split, or its undoing, the person asked for since this was last asked.
    pub fn take_split(&mut self) -> Option<(GroupKey, usize, bool)> {
        self.split.take()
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
            .shown()
            .cloned()
            .filter(|_| std::mem::take(&mut self.opening))
        else {
            return;
        };
        let form = match store.feed().get(&key) {
            Some(Row::Api(a)) => {
                SendForm::new(a).map(|f| SendView::new(f, store.seen_in(&key).to_vec()))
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
    pub fn copied(&mut self, feed: &Feed, speakers: &[Speaker]) -> bool {
        let (Some(form), Some(key)) = (self.copy.take(), self.shown()) else {
            return false;
        };
        let text = feed
            .get(key)
            .and_then(|row| record_detail::copy(row, form, speakers));
        self.said = match text.map(|t| clipboard::write_text(clipboard::Selection::Clipboard, &t)) {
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
            PanelIntent::Sort | PanelIntent::Attacker | PanelIntent::Row(_) if !list_shown => {
                return Err("the panel showed a detail, not the list".to_owned());
            }
            PanelIntent::Sort if seen.sort.is_none() => {
                return Err("the panel offered no sort".to_owned());
            }
            PanelIntent::Attacker if seen.attacker.is_none() => {
                return Err("the panel offered no such filter".to_owned());
            }
            PanelIntent::Attacker => {
                self.attacker = !self.attacker;
                self.rebuild();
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
                    (Some(Act::Split(part, split)), None) => {
                        let Some(RowKey::Group(g) | RowKey::Observed(g)) = &self.selected else {
                            unreachable!("a part of an address is split in an endpoint's detail")
                        };
                        self.split = Some((g.clone(), part, split));
                        // Its rows are other endpoints' now, which the list shows.
                        self.detail = false;
                        self.member = None;
                    }
                    (Some(Act::Member(k)), None) => {
                        let of = self.selected.as_ref().and_then(|s| self.records.get(s));
                        let Some(m) = of.and_then(|r| r.members.get(k)) else {
                            return Err("the endpoint no longer has that request".to_owned());
                        };
                        self.member = Some(m.clone());
                        self.detail_first = 0;
                    }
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
                            folds.insert(s.clone());
                        }
                        self.first = self.first.min(self.total().saturating_sub(1));
                    }
                    RowRef::Row(key) if self.records.contains_key(key) => {
                        self.selected = Some(key.clone());
                        self.member = self.records[key].members.first().cloned();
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
    use crate::panel_document::room;
    use apiclient_view::endpoint::{
        Basis, GroupParam, GroupRow, ObservedRequest, ObservedRow, Operation, Outcome, Part,
    };
    use apiclient_view::identity::{Identity, Kind};
    use apiclient_view::surface::{
        AddressRoot, ApiRow, Assumption, AttackerPart, AttackerRoots, AttackerRoute, Delivery,
        Domain, Example, FindingDelivery, FindingRow, LeftRequest, Missing, Param, ParkedRow,
        ParkedSearch, PartKind, Provenance, RecordClass, RequestPart, Root, Search, Segment,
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
            operations_by_example: false,
            sent_here: Default::default(),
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
            witnesses: [(
                0,
                Some(std::sync::Arc::new(Witness {
                    relies: 0,
                    verification: Verification::Candidate,
                    world: "w".to_owned(),
                    work: 1,
                    acts: None,
                    assumed: apiclient_view::assumptions::AssumptionLog::default()
                        .set(0, apiclient_view::assumptions::FactList::Assumed)
                        .expect("the empty set"),
                    proof: None,
                })),
            )]
            .into(),
        }))
    }

    /// `row` in `feed`, a record in an endpoint of its own as the zone states it.
    /// The API list of a person on `https://www.a.test/`.
    fn api_list() -> RecordList {
        let mut l = RecordList::new(Tab::Api);
        l.on_page("https://www.a.test/");
        l
    }

    fn put(feed: &mut Feed, row: Row) {
        if let Row::Api(a) = &row {
            feed.upsert(Row::Group(Box::new(GroupRow {
                key: endpoint_of(a),
                kind: a.kind,
                records: vec![(a.partition.clone(), a.identity)],
                grades: [1, 0, 0],
                security: 0,
                params: vec![],
                observed: vec![],
                split: vec![],
            })));
        }
        feed.upsert(row);
    }

    fn endpoint_of(a: &ApiRow) -> GroupKey {
        let to = Url::parse(a.resolved.as_ref().unwrap_or(&a.partition)).unwrap();
        GroupKey {
            origin: to.origin().ascii_serialization(),
            method: "GET".to_owned(),
            template: vec![Part::Literal(a.identity.digest.to_string())],
            operation: None,
        }
    }

    /// The record `row` and its endpoint gone from `feed`.
    fn gone(feed: &mut Feed, row: Row) {
        let Row::Api(a) = &row else { unreachable!() };
        feed.remove(&RowKey::Group(endpoint_of(a)));
        feed.remove(&row.key());
    }

    /// What the page sent to `path`, three times.
    fn sent(kind: RequestKind, path: &str) -> Row {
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
                beside: 0,
                credentialed: true,
                cookies: vec!["session".to_owned()],
                outcome: Outcome::Answered {
                    status: 200,
                    from_cache: false,
                    mime: "application/json".to_owned(),
                },
            }],
        }))
    }

    fn mains(s: &PanelState) -> Vec<&str> {
        s.rows.iter().map(|r| r.main.as_str()).collect()
    }

    /// A finding row, a request finding where `request` states the request that left.
    fn finding_row(digest: u128, request: Option<LeftRequest>, not_asked: bool) -> Row {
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
            input_class: vec![],
            not_asked: if not_asked {
                vec![RequestPart::Path]
            } else {
                vec![]
            },
            attack: "[]".to_owned(),
            recipe_digest: "ab".to_owned(),
            recipe: "00".to_owned(),
        }))
    }

    fn parked_row(sink: &str) -> Row {
        parked_with(sink, vec![])
    }

    fn parked_with(sink: &str, searches: Vec<ParkedSearch>) -> Row {
        Row::Parked(Box::new(ParkedRow {
            partition: "https://a.test".to_owned(),
            search: Search {
                sink: sink.to_owned(),
                source: "location.hash".to_owned(),
            },
            class: RecordClass::SinkFinding,
            searches,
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
        put(&mut feed, api(3, "/a"));
        l.fold(&feed);
        let v = l.view(room(10), &feed, &[]);
        assert_eq!(v.rows.len(), 5, "{:?}", mains(&v));
        assert!(v.rows[0].main.ends_with("Proven (2)"));
        assert!(!v.rows[1].sub.contains("the server was not asked"));
        assert!(v.rows[2].sub.starts_with("the server was not asked"));
        assert!(v.rows[3].main.ends_with("Reached, not proven (1)"));
        assert!(v.rows[3].sub.contains("not mean"));
        assert_eq!(l.count(Section::Proven), (2, 2));
    }

    /// A payload that ran only with something forced stands apart from what an attacker reaches, folded, and is no
    /// unproven search; one another run still searches for stays with those.
    #[test]
    fn what_ran_only_forced_stands_apart() {
        let search = |missing: &[&str]| ParkedSearch {
            route: AttackerRoute::Tried,
            tried: 1,
            reached: 1,
            over: !missing.is_empty(),
            why: (!missing.is_empty()).then(|| "forced".to_owned()),
            missing: missing
                .iter()
                .map(|name| Missing {
                    of: Assumption {
                        kind: "absent-arm".to_owned(),
                        name: (*name).to_owned(),
                    },
                    by: vec![],
                })
                .collect(),
            sender_demand: vec![],
            policy_blocks: vec![],
            delivery: FindingDelivery::default(),
        };
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Findings));
        let two = search(&["location.search", "navigator.webdriver"]);
        feed.upsert(parked_with("eval", vec![two, search(&["location.search"])]));
        feed.upsert(parked_with(
            "innerHTML",
            vec![search(&["location.search"]), search(&[])],
        ));
        // One whose way without that is still to come claims nothing of the sink.
        feed.upsert(parked_with(
            "setTimeout",
            vec![ParkedSearch {
                route: AttackerRoute::Open,
                over: false,
                ..search(&["location.search"])
            }],
        ));
        l.fold(&feed);
        assert_eq!(l.count(Section::Unproven).0, 2);
        assert_eq!(l.count(Section::Forced).0, 1);
        // What is still to try says so while the solver works, and is not finished once it does not.
        // Both open rows say it, so their heading does.
        let sub = |l: &RecordList, feed: &Feed| l.view(room(10), feed, &[]).rows[0].sub.clone();
        assert!(sub(&l, &feed).starts_with("each still being tried"));
        assert!(l.solver_works(false, &feed) && !l.solver_works(false, &feed));
        assert!(sub(&l, &feed).starts_with("each not finished"));
        let v = l.view(room(10), &feed, &[]);
        assert_eq!(v.rows.len(), 4, "{:?}", mains(&v));
        assert!(v.rows[0].main.ends_with("Reached, not proven (2)"));
        assert!(v.rows[1..3].iter().all(|r| r.tone == RowTone::Attacker));
        assert!(v.rows[3].main.ends_with("Not attacker reachable (1)"));
        l.act(PanelIntent::Row(3), &v).unwrap();
        let v = l.view(room(10), &feed, &[]);
        assert_eq!(v.rows[4].tone, RowTone::Plain);
        assert!(
            v.rows[4]
                .sub
                .starts_with("needs the query of the page's address to be other"),
            "{}",
            v.rows[4].sub
        );
        assert!(!v.rows[4].sub.contains("webdriver"));
    }

    /// The attacker's filter leaves the requests an attacker chooses a part of or makes the page send, under what the person typed, and gives the
    /// rest back.
    #[test]
    fn what_an_attacker_has_a_part_in_is_a_filter() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        put(&mut feed, api(1, "/plain"));
        let Row::Api(mut a) = api(2, "/chosen") else {
            unreachable!()
        };
        a.attacker = Some(AttackerRoots {
            address: Some("location.hash".to_owned()),
            headers: vec![],
            body: vec![],
            victim_act: false,
        });
        a.part.part = PartKind::Shaped;
        put(&mut feed, Row::Api(a));
        let Row::Api(mut a) = api(3, "/sent") else {
            unreachable!()
        };
        a.part = AttackerPart {
            part: PartKind::Triggered,
            victim_act: None,
            triggers: vec![Delivery {
                victim_act: true,
                sources: r#"[{"source":"message.data","delivery":"cross-document-message"}]"#
                    .to_owned(),
            }],
        };
        a.safe_method = false;
        let said: Vec<String> = record_detail::lines(&Row::Api(a.clone()), false, None, true, 200)
            .iter()
            .map(|l| format!("{} {}", l.label, l.value))
            .collect();
        for line in [
            " an attacker can make the page send this",
            "method GET may change something on the server",
            "takes a message from the attacker's page",
            "and an act of the person's on the page",
        ] {
            assert!(said.iter().any(|s| s == line), "{line} in {said:?}");
        }
        // One no run fed that alone has sent is a learned request like any other.
        let mut unproven = a.clone();
        unproven.identity.digest = 4;
        unproven.part.part = PartKind::Unproven;
        let unproven = Row::Api(unproven);
        let lines = record_detail::lines(&unproven, false, None, true, 200);
        assert!(!lines.iter().any(|l| l.value.contains("attacker")));
        assert_eq!(
            record_detail::copy(&unproven, crate::record_detail::CopyForm::Page, &[]),
            None
        );
        put(&mut feed, unproven);
        put(&mut feed, Row::Api(a));
        assert!(l.fold(&feed));
        let v = l.view(room(10), &feed, &[]);
        assert_eq!((v.attacker, v.rows.len()), (Some(false), 5));
        l.act(PanelIntent::Attacker, &v).unwrap();
        let v = l.view(room(10), &feed, &[]);
        assert_eq!((v.attacker, v.rows.len()), (Some(true), 3));
        assert!(v.rows[1].main.contains("/chosen"));
        assert!(
            v.rows[2]
                .sub
                .starts_with("an attacker can make the page send this")
        );
        l.act(PanelIntent::Attacker, &v).unwrap();
        assert_eq!(l.view(room(10), &feed, &[]).rows.len(), 5);
    }

    /// Rows sort by address, or in the order learned; a replaced row keeps its place in that order, and a removed one
    /// leaves the list.
    #[test]
    fn requests_sort_and_fold_from_the_feed() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        for (d, a) in [(1, "/c"), (2, "/a"), (3, "/b")] {
            put(&mut feed, api(d, a));
        }
        assert!(l.fold(&feed));
        assert!(!l.fold(&feed), "an unchanged feed is no change");
        let shown = l.view(room(9), &feed, &[]);
        assert_eq!(mains(&shown)[1..], ["/a", "/b", "/c"]);
        l.act(PanelIntent::Sort, &shown).unwrap();
        put(&mut feed, api(1, "/z"));
        gone(&mut feed, api(2, "/a"));
        l.fold(&feed);
        assert_eq!(mains(&l.view(room(9), &feed, &[]))[1..], ["/z", "/b"]);
    }

    /// The filter reads a row's words and the engine's, and a section it empties has no heading; a folded section shows
    /// its heading alone.
    #[test]
    fn the_filter_and_the_folds() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        put(&mut feed, api(1, "/users"));
        let Row::Api(mut post) = api(2, "/orders") else {
            unreachable!()
        };
        post.method = "POST".to_owned();
        post.credentials = vec![None];
        put(&mut feed, Row::Api(post));
        l.fold(&feed);
        for (words, left) in [
            ("ORDERS post", &["/orders"][..]),
            ("credentials include", &["/users"]),
            ("nothing-like-it", &[]),
        ] {
            l.filter(&Words::of(words));
            let v = l.view(room(9), &feed, &[]);
            assert_eq!(mains(&v).get(1..).unwrap_or_default(), left, "{words}");
        }
        assert_eq!(l.view(room(9), &feed, &[]).total, 0);
        l.filter(&Words::default());
        let shown = l.view(room(9), &feed, &[]);
        l.act(PanelIntent::Row(0), &shown).unwrap();
        assert_eq!(l.view(room(9), &feed, &[]).total, 1);
        l.filter(&Words::of("users"));
        assert_eq!(
            l.view(room(9), &feed, &[]).total,
            2,
            "a filter looks into a folded section"
        );
        l.filter(&Words::default());
        assert_eq!(l.view(room(9), &feed, &[]).total, 1, "which stays folded");
    }

    /// What the page itself sent stands beside the solver's requests with its own words, the documents and the files it
    /// loaded each under a folded heading, and its copy is the request as it was sent.
    #[test]
    fn what_the_page_sent() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        put(&mut feed, api(1, "/orders"));
        feed.upsert(sent(RequestKind::Call, "orders"));
        feed.upsert(sent(RequestKind::Page, "home"));
        feed.upsert(sent(RequestKind::Asset, "app.js"));
        l.fold(&feed);
        let shown = l.view(room(9), &feed, &[]);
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
        let Row::Observed(mut users) = sent(RequestKind::Call, "users/7") else {
            unreachable!()
        };
        users.key.template = vec![
            Part::Literal("users".to_owned()),
            Part::Param {
                before: String::new(),
                behind: String::new(),
                name: "users id".to_owned(),
                basis: Basis::Likely,
            },
        ];
        let q = &mut users.requests[0].params;
        let mut id = q[0].clone();
        (id.name, id.location) = ("users id".to_owned(), "path".to_owned());
        q.insert(0, id);
        let many = record_detail::observed_address(&users);
        assert_eq!(many, "/users/<user id>?q=b%20c", "it held several values");
        users.requests[0].params[0].examples.truncate(1);
        let one = record_detail::observed_address(&users);
        assert_eq!(one, "/users/b%20c?q=b%20c", "and here one");
        l.act(PanelIntent::Row(2), &shown).unwrap();
        let d = l
            .view(room(99), &feed, &[])
            .detail
            .expect("the detail is shown");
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
        let copied = record_detail::copy(&sent(RequestKind::Call, "orders"), CopyForm::Curl, &[]);
        assert_eq!(
            copied.as_deref(),
            Some("curl --globoff 'https://a.test/orders?q=b%20c' \\\n  -H 'x-key: k1'")
        );
    }

    /// The solver's records of an endpoint and what the page itself sent there are one row that says both. Its detail opens
    /// on the page's request, shows the others with a click, and stays on the request a person reads where the zone groups
    /// it under another endpoint.
    #[test]
    fn an_endpoint_is_one_row() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        let Row::Observed(mut page) = sent(RequestKind::Call, "orders") else {
            unreachable!()
        };
        let group = |name: &str, records: &[u128], observed: Vec<GroupKey>| {
            let of = |d: &u128| {
                let kind = Kind::Endpoint;
                ("https://a.test".to_owned(), Identity { kind, digest: *d })
            };
            GroupRow {
                key: GroupKey {
                    template: vec![Part::Literal(name.to_owned())],
                    ..page.key.clone()
                },
                kind: RequestKind::Call,
                records: records.iter().map(of).collect(),
                grades: [0; 3],
                security: 0,
                params: vec![],
                observed,
                split: vec![],
            }
        };
        let one = group("orders", &[1, 2, 3], vec![page.key.clone()]);
        page.group = Some(one.key.clone());
        feed.upsert(Row::Observed(page.clone()));
        feed.upsert(Row::Group(Box::new(one.clone())));
        for (d, address) in [(1, "/orders"), (2, "/orders"), (3, "/orders/")] {
            feed.upsert(api(d, address));
        }
        l.fold(&feed);
        let shown = l.view(room(9), &feed, &[]);
        assert_eq!(mains(&shown)[1..], ["/orders?q"], "a row over them all");
        assert_eq!(l.count(Section::Requests), (1, 1));
        assert_eq!(
            shown.rows[1].sub,
            "sent by this page \u{B7} 3 times \u{B7} answered 200 \u{B7} with cookies \u{B7} 3 requests",
            "the two records that read the same are one of its requests"
        );
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = l.view(room(99), &feed, &[]);
        let d = shown.detail.clone().expect("the detail is shown");
        assert_eq!(d.title, "GET /orders?q=b%20c");
        assert_eq!(d.lines[0].label, "Request 1 of 3 here");
        l.act(PanelIntent::Line(2), &shown).unwrap();
        let d = l
            .view(room(99), &feed, &[])
            .detail
            .expect("the detail is shown");
        assert_eq!(
            (d.title.as_str(), d.lines[1].label.as_str()),
            ("GET /orders/", "the page's")
        );

        feed.remove(&RowKey::Group(one.key.clone()));
        feed.upsert(Row::Group(Box::new(group("orders ", &[3], vec![]))));
        feed.upsert(Row::Group(Box::new(group("orders  ", &[1, 2], vec![]))));
        page.group = None;
        feed.upsert(Row::Observed(page));
        l.fold(&feed);
        let shown = l.view(room(9), &feed, &[]);
        assert_eq!(
            shown.detail.as_ref().expect("still shown").title,
            "GET /orders/"
        );
        l.act(PanelIntent::List, &shown).unwrap();
        let shown = l.view(room(9), &feed, &[]);
        assert_eq!(
            mains(&shown)[1..],
            ["/orders", "/orders/", "/orders?q=b%20c"]
        );
        assert_eq!(shown.selected, Some(2), "the row that holds the request");
        assert_eq!(l.count(Section::Requests), (3, 3));
    }

    /// The page's own site's requests stand first and each other site's under a heading of its own, by the registrable
    /// domain, and all of them count as requests; where the person moves on to another site, that one's stand first.
    #[test]
    fn requests_stand_by_the_site_they_go_to() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        for (d, a) in [
            (1, "https://x.example.co.uk/1"),
            (2, "https://api.a.test/2"),
            (3, "https://example.co.uk/3"),
            (4, "https://b.test/4"),
        ] {
            let Row::Api(mut a) = api(d, a) else {
                unreachable!()
            };
            a.resolved = Some(a.address.clone());
            put(&mut feed, Row::Api(a));
        }
        l.fold(&feed);
        let shown = l.view(room(99), &feed, &[]);
        assert_eq!(
            mains(&shown),
            [
                "\u{25be} Requests (1)",
                "https://api.a.test/2",
                "\u{25be} Requests to b.test (1)",
                "https://b.test/4",
                "\u{25be} Requests to example.co.uk (2)",
                "https://example.co.uk/3",
                "https://x.example.co.uk/1",
            ]
        );
        assert_eq!(l.count(Section::Requests), (4, 4));
        l.act(PanelIntent::Row(4), &shown).unwrap();
        assert_eq!(l.view(room(99), &feed, &[]).total, 5);
        assert!(!l.on_page("https://a.test/other"));
        assert!(l.on_page("https://b.test/"));
        let shown = l.view(room(99), &feed, &[]);
        assert_eq!(
            mains(&shown)[1..3],
            ["https://b.test/4", "\u{25be} Requests to a.test (1)"]
        );
        assert_eq!(l.count(Section::Requests), (4, 4));
    }

    /// A batch states several operations at one address, so it stands in the row of each, named by it, and still in one where
    /// another has gone.
    #[test]
    fn a_batch_stands_in_the_row_of_each_operation() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        let Row::Api(a) = api(1, "/gql") else {
            unreachable!()
        };
        let row = |member: &str, value: &str| GroupRow {
            key: GroupKey {
                operation: Some(Operation {
                    member: member.to_owned(),
                    value: value.to_owned(),
                }),
                ..endpoint_of(&a)
            },
            kind: RequestKind::Call,
            records: vec![(a.partition.clone(), a.identity)],
            grades: [1, 0, 0],
            security: 0,
            params: vec![],
            observed: vec![],
            split: vec![],
        };
        let (cart, user) = (
            row("operationName", "GetCart"),
            row("sha256Hash", "0123456789abcdef"),
        );
        feed.upsert(Row::Api(a.clone()));
        feed.upsert(Row::Group(Box::new(cart.clone())));
        feed.upsert(Row::Group(Box::new(user)));
        l.fold(&feed);
        let shown = l.view(room(9), &feed, &[]);
        assert_eq!(
            mains(&shown)[1..],
            ["/gql GetCart", "/gql query 01234567\u{2026}"]
        );
        l.act(PanelIntent::Row(1), &shown).unwrap();
        feed.remove(&RowKey::Group(cart.key));
        l.fold(&feed);
        let shown = l.view(room(9), &feed, &[]);
        let d = shown.detail.as_ref().expect("the request is still shown");
        assert_eq!(d.title, "GET /gql query 01234567\u{2026}");
        // What changes in the record reaches the row that is left.
        let mut again = a;
        again.driven = true;
        feed.upsert(Row::Api(again));
        l.fold(&feed);
        l.act(PanelIntent::List, &shown).unwrap();
        let shown = l.view(room(9), &feed, &[]);
        assert_eq!(mains(&shown)[1..], ["/gql query 01234567\u{2026}"]);
        assert!(
            shown.rows[1]
                .sub
                .starts_with("in code this visit did not run")
        );
    }

    /// A part of an address taken for a value by its looks says so and is split with a click, which asks the zone and goes
    /// back to the list; a part that was split is put together the same way, and one the page's code computed offers
    /// neither. An operation is named beside the address it shares.
    #[test]
    fn a_guess_is_split_and_put_together() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        let part = |name: &str, basis: Basis| Part::Param {
            before: String::new(),
            behind: String::new(),
            name: name.to_owned(),
            basis,
        };
        let Row::Api(a) = api(1, "/y/2024/7") else {
            unreachable!()
        };
        let mut g = GroupRow {
            key: GroupKey {
                template: vec![
                    Part::Literal("y".to_owned()),
                    part("y id", Basis::Likely),
                    part("id", Basis::Computed),
                ],
                operation: Some(Operation {
                    member: "operationName".to_owned(),
                    value: "Wins".to_owned(),
                }),
                ..endpoint_of(&a)
            },
            kind: RequestKind::Call,
            records: vec![(a.partition.clone(), a.identity)],
            grades: [1, 0, 0],
            security: 0,
            params: vec![GroupParam {
                name: "y id".to_owned(),
                basis: Basis::Likely,
                distinct: 3,
                values: vec!["2024".to_owned(), "2025".to_owned()],
            }],
            observed: vec![],
            split: vec![],
        };
        feed.upsert(Row::Api(a));
        feed.upsert(Row::Group(Box::new(g.clone())));
        l.fold(&feed);
        let shown = l.view(room(9), &feed, &[]);
        assert_eq!(mains(&shown)[1..], ["/y/2024/7 Wins"]);
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = l.view(room(99), &feed, &[]);
        let d = shown.detail.as_ref().expect("the detail is shown");
        assert_eq!(d.title, "GET /y/2024/7 Wins");
        assert!(
            d.lines[1]
                .value
                .starts_with("taken for an id by its looks, like")
        );
        let acts = |d: &Detail| -> Vec<(usize, Option<Act>)> {
            let acts = d.lines.iter().map(|l| l.act).enumerate();
            acts.filter(|(_, a)| matches!(a, Some(Act::Split(..))))
                .collect()
        };
        let [(at, Some(Act::Split(1, true)))] = acts(d)[..] else {
            panic!("{d:?}")
        };
        l.act(PanelIntent::Line(at), &shown).unwrap();
        assert_eq!(l.take_split(), Some((g.key.clone(), 1, true)));
        assert_eq!(l.take_split(), None);

        feed.remove(&RowKey::Group(g.key.clone()));
        g.key.template[1] = Part::Literal("2024".to_owned());
        g.split = vec![1];
        feed.upsert(Row::Group(Box::new(g)));
        l.fold(&feed);
        let shown = l.view(room(9), &feed, &[]);
        assert!(shown.detail.is_none(), "the list shows what the split made");
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = l.view(room(99), &feed, &[]);
        let d = shown.detail.as_ref().expect("the detail is shown");
        assert!(matches!(acts(d)[..], [(_, Some(Act::Split(1, false)))]));
    }

    /// What names no endpoint, a page, a file or an address no run worked out, stands under a folded heading of its own and
    /// out of the count of requests; a filter looks into it, and what is folded while it is set is forgotten with it.
    #[test]
    fn what_names_no_endpoint_is_folded() {
        let (mut feed, mut l) = (Feed::default(), api_list());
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
            put(&mut feed, Row::Api(a));
        }
        l.fold(&feed);
        let shown = l.view(room(9), &feed, &[]);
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
        assert_eq!(l.view(room(9), &feed, &[]).total, 7);
        l.filter(&Words::of("home"));
        let shown = l.view(room(9), &feed, &[]);
        assert_eq!(mains(&shown), ["\u{25be} Pages (1)", "/home"]);
        l.act(PanelIntent::Row(0), &shown).unwrap();
        assert_eq!(l.view(room(9), &feed, &[]).total, 1);
        l.filter(&Words::default());
        assert_eq!(l.view(room(9), &feed, &[]).total, 7);
        l.filter(&Words::of("home"));
        assert_eq!(l.view(room(9), &feed, &[]).total, 2);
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
            let whole = l.view(room(99), &feed, &[]).rows;
            assert_eq!(whole.len(), l.total());
            for first in 0..whole.len() {
                l.first = first;
                let seen = l.view(room(7), &feed, &[]);
                let to = first + seen.rows.len();
                assert_eq!(seen.rows, whole[first..to], "{first}");
                // The view the pager stops at, and none before it, ends with the last row.
                assert_eq!(to == whole.len(), Some(first) >= seen.last, "{first}");
            }
            if !folded {
                l.folded[0].insert(all_of(Section::Proven));
            }
        }
        l.folded[0].clear();
        l.first = 0;
        let sub = |l: &RecordList, k: usize| l.view(room(99), &feed, &[]).rows[k].sub.clone();
        let link = "through innerHTML \u{B7} proven in several steps";
        assert_eq!(sub(&l, 0), format!("each {link}"));
        assert_eq!(sub(&l, 1), "");
        l.filter(&Words::of("server"));
        assert!(sub(&l, 0).starts_with("each the server was not asked"));
        l.filter(&Words::default());
        for d in 1..20 {
            feed.remove(&finding_row(d, None, false).key());
        }
        l.fold(&feed);
        assert_eq!(l.count(Section::Proven), (1, 1));
        assert_eq!(
            l.view(room(99), &feed, &[]).rows[1].sub,
            link,
            "one row says its own"
        );
    }

    /// What the panel did not offer is refused, and the pager moves by what it showed.
    #[test]
    fn intents_against_what_was_shown() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        for (d, a) in [(1, "/c"), (2, "/a"), (3, "/b")] {
            put(&mut feed, api(d, a));
        }
        l.fold(&feed);
        let shown = l.view(room(2), &feed, &[]);
        assert!(moved(&shown, 2, -2).is_none());
        assert!(
            l.act(PanelIntent::Row(2), &shown).is_err(),
            "slot 2 showed nothing"
        );
        assert!(l.act(PanelIntent::List, &shown).is_err());
        assert!(l.act(PanelIntent::Send, &shown).is_err());
        l.show_from(moved(&shown, 2, 9).expect("rows stand below"));
        let shown = l.view(room(2), &feed, &[]);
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
        let (mut feed, mut l) = (Feed::default(), api_list());
        put(&mut feed, api(1, "/s"));
        l.fold(&feed);
        let shown = l.view(room(2), &feed, &[]);
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = l.view(room(2), &feed, &[]);
        let d = shown.detail.clone().expect("the detail is shown");
        assert_eq!((d.title.as_str(), d.first, d.gone), ("GET /s", 0, false));
        let last = l.view(room(40), &feed, &[]).detail.unwrap().lines.len() - 1;
        let whole = l.view(room(40), &feed, &[]);
        assert!(
            whole.detail.as_ref().unwrap().lines[last]
                .label
                .contains("Engine record")
        );
        l.act(PanelIntent::Line(last), &whole).unwrap();
        let shown = l.view(room(2), &feed, &[]);
        let d = shown.detail.clone().expect("the detail is shown");
        assert!(d.total > d.lines.len(), "the small area pages the detail");
        assert!(l.act(PanelIntent::Sort, &shown).is_err());
        assert!(moved(&shown, 2, -1).is_none());
        l.show_from(moved(&shown, 2, 1).expect("lines stand below"));
        assert_eq!(l.view(room(2), &feed, &[]).detail.unwrap().first, 1);
        gone(&mut feed, api(1, "/s"));
        l.fold(&feed);
        let shown = l.view(room(2), &feed, &[]);
        assert!(shown.detail.as_ref().unwrap().gone);
        l.act(PanelIntent::List, &shown).unwrap();
        assert_eq!(l.view(room(2), &feed, &[]).detail, None);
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
        let row = &l.view(room(10), &feed, &[]).rows[1];
        assert!(row.main.contains("the text after # in the page's address"));
        assert!(row.sub.starts_with("POST https://attacker.test/x"));
    }
}
