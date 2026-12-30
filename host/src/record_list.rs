//! The solver panel's Findings and API lists as the zone keeps them: the record store's rows of each folded from the feed
//! as they land, in sections a person can fold, passed through the text filter and sorted, with the selected row's detail
//! (record_detail.rs) in the list's place. An unproven search stands under the proven findings, in a section that says it is no
//! verdict. An intent is validated against the rows that the panel showed, so a click names the row that the person saw.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use apiclient_view::endpoint::{GroupKey, Part, RequestKind};
use apiclient_view::identity::Identity;
use apiclient_view::surface::{Change, Feed, MadeBy, Row, RowKey};
use apiclient_zone::record_store::RecordStore;

use apiclient_window::clipboard::{self, Contents, Selection};
use url::Url;

use crate::fetch::ZoneFetch;
use crate::field_values::apart::{Holds, Level, Part as Apart};
use crate::field_values::{self, FieldValues, Known, Leaf, Leaves, Request, Way};
use crate::panel_state::{
    self, Detail, Heading, PanelIntent, PanelState, RowRef, RowTone, RowView, Section, Site, Sort,
    Tab,
};
use crate::person_send::{self, Adds, Speaker};
use crate::poc_steps;
use crate::record_detail::{
    self, Act, COPY_FORMS, Choice, Choices, CopyForm, DetailLine, Lines, Opened, Spot,
};
use crate::record_row::{self, Asker, Record};
use crate::request_text::RequestText;
use crate::send_form::{Asks, Goes, Reply, SendForm, SendView, Sent};
use crate::site;
use crate::text_filter::Words;

/// A row's place in the list: its heading, who has the page make it (where that sorts), whether its address says nothing (where that sorts), whether it rests on a claim about the server and whether it waits for the person, its sort value (its address where
/// that sorts, and the order the product learned it in), and the row.
type Place = (Heading, (Option<Asker>, [bool; 3]), (String, u64), RowKey);

/// Of a part of an endpoint's path, by its place, the endpoint that likely lists its values: `RecordStore::list_of`.
pub type ListOf<'a> = &'a dyn Fn(&GroupKey, usize) -> Option<GroupKey>;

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

/// What the person had put on the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copied {
    pub form: CopyForm,
    /// How many characters it has.
    pub units: usize,
    /// The row that it is of, as the list has it.
    pub of: String,
}

/// The selected row, the one of its requests that is shown, and its form.
type Waits = (RowKey, Option<RowKey>, SendView);

#[derive(Debug)]
pub struct RecordList {
    /// Which tab's rows it holds: Findings or Api.
    tab: Tab,
    /// The feed revision folded.
    seen: u64,
    learned: u64,
    records: HashMap<RowKey, Record>,
    /// The values of each API record, and of each request that the page sent.
    leaves: HashMap<RowKey, Vec<Leaves>>,
    /// The pages whose solvers have run what they can reach.
    done: HashSet<u64>,
    /// The endpoints each record, and each address the page itself sent to, stands in: a batch is a request of several.
    grouped: HashMap<RowKey, BTreeSet<GroupKey>>,
    /// And the rows each endpoint holds.
    held: HashMap<GroupKey, Vec<RowKey>>,
    words: Words,
    /// Whether only what an attacker reaches is listed.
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
    selected: Option<RowKey>,
    /// The one of a selected endpoint's requests whose detail is shown.
    member: Option<RowKey>,
    /// Whether the selected row's detail is shown in place of the list.
    detail: bool,
    /// The copy of the shown record the person asked for, and what the last one did.
    copy: Option<CopyForm>,
    said: String,
    /// The Send form of the shown record, where the person opened it, and whether they asked to send it.
    form: Option<SendView>,
    /// What the solver makes for forms that are gone.
    stops: Vec<(MadeBy, u32)>,
    /// What servers answered last to the person's sends, by their requests.
    answers: HashMap<Identity, Reply>,
    /// The forms that wait for the reply of the one that is open, or of one that waits itself.
    waiting: Vec<Waits>,
    /// The form that the next one follows, and the field of it that the person chose a value of another request for.
    chosen: Option<(SendView, usize)>,
    /// The value that the next form begins with, by its place among those of the endpoint.
    with: Option<(usize, usize)>,
    send: bool,
    opening: bool,
    /// What of a detail the person has opened.
    opened: Opened,
    /// The guessed part of an endpoint's address the person asked to split, or to put together again: the endpoint, the
    /// part's place in its path, and which.
    split: Option<(GroupKey, usize, bool)>,
    /// Whether the person asked for the shown finding's address to be opened.
    open: bool,
}

/// The heading of all of `section`.
fn all_of(section: Section) -> Heading {
    let site = Site::Own;
    Heading { section, site }
}

/// The heading `h`, which holds `n` rows the filter passes, all of which say `common`.
fn heading(h: &Heading, n: usize, common: &[&str], folded: bool) -> RowView {
    let (name, sub) = panel_state::section_words(h.section);
    let (name, sub) = match &h.site {
        Site::Own => (name.to_owned(), sub),
        Site::Checked => (
            format!("{name} behind a check"),
            "in the page's code, and not reached by this visit",
        ),
        Site::Other => (
            format!("{name} to other sites"),
            "each address has its server",
        ),
        Site::Unknown => (
            format!("{name} to an unknown server"),
            "no run worked out which",
        ),
    };
    RowView {
        fields: Vec::new(),
        reach: None,
        key: RowRef::Section(h.clone()),
        lead: n.to_string(),
        main: name,
        mark: None,
        sub: if common.is_empty() {
            sub.to_owned()
        } else {
            format!("each {}", common.join(" \u{B7} "))
        },
        tone: RowTone::Heading { folded },
    }
}

/// What the row of `key` is called under a heading: an address that a frame of another site asks its own server for has that server.
fn called(h: &Heading, key: &RowKey, view: &RowView) -> String {
    let is_bare = h.site == Site::Other && view.main.starts_with('/');
    match key {
        RowKey::Group(of) | RowKey::Observed(of) if is_bare => {
            format!("{}{}", of.origin, view.main)
        }
        _ => view.main.clone(),
    }
}

/// A field by which the forms of an endpoint are told apart, with what each has there, which leads to the first of those.
fn parted(l: &mut Lines, of: &Level) {
    let said = |part: &Apart| match &part.holds {
        Holds::Constant(text) if text.is_empty() => "(empty)".to_owned(),
        Holds::Constant(text) => text.clone(),
        Holds::Other => "anything else".to_owned(),
        Holds::Nothing => "without it".to_owned(),
    };
    let choice = |(at, part): (usize, &Apart)| Choice {
        text: match part.forms.len() {
            1 => said(part),
            forms => format!("{} \u{D7} {forms}", said(part)),
        },
        known: Known::Example,
        is_shown: at == of.shown,
        act: Some(Act::Member(part.forms[0])),
    };
    l.field(&of.name, &said(&of.parts[of.shown]));
    let all = of.parts.iter().enumerate().map(choice).collect();
    l.offers(Choices::of(all, "told apart by", Vec::new()));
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
            leaves: HashMap::new(),
            done: HashSet::new(),
            grouped: HashMap::new(),
            held: HashMap::new(),
            words: Words::default(),
            attacker: false,
            sort: Sort::Asker,
            list: BTreeSet::new(),
            // What names no endpoint is a heading with its count until the person looks
            // into it.
            page: None,
            folded: [
                [Section::Pages, Section::Undetermined, Section::Assets]
                    .map(all_of)
                    .into(),
                BTreeSet::new(),
            ],
            tallies: BTreeMap::new(),
            selected: None,
            member: None,
            detail: false,
            copy: None,
            said: String::new(),
            form: None,
            stops: Vec::new(),
            answers: HashMap::new(),
            waiting: Vec::new(),
            chosen: None,
            with: None,
            send: false,
            opening: false,
            opened: Opened::default(),
            split: None,
            open: false,
        }
    }

    /// The heading `r` stands under. The site its request goes to is decided by its registrable domain alone.
    fn heading_of(&self, key: &RowKey, r: &Record) -> Heading {
        let mut h = all_of(r.section);
        if let (Section::Requests, RowKey::Group(g) | RowKey::Observed(g)) = (r.section, key) {
            let to = Url::parse(&g.origin, None);
            h.site = match to.as_ref().and_then(site::host) {
                None => Site::Unknown,
                Some(s) if self.page.as_deref() != Some(s) => Site::Other,
                Some(_) if r.asker == Asker::Nobody => Site::Checked,
                Some(_) => Site::Own,
            };
        }
        h
    }

    /// The person sees the page at `url` now; whether that is of another site than the one before.
    pub fn on_page(&mut self, url: &str) -> bool {
        let url = Url::parse(url, None);
        let site = url.as_ref().and_then(site::host).map(str::to_owned);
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
        let is_by_address = self.tab == Tab::Api && self.sort != Sort::Learned;
        let asker = (self.tab == Tab::Api && self.sort == Sort::Asker).then_some(r.asker);
        let h = self.heading_of(key, r);
        let by = match is_by_address {
            true => format!("{}\n{}", called(&h, key, &r.view), r.view.lead),
            false => String::new(),
        };
        let says_nothing = is_by_address && r.says_nothing();
        (
            h,
            (asker, [says_nothing, r.not_asked, r.waits]),
            (by, r.learned),
            key.clone(),
        )
    }

    /// Whether the person's filter and the attacker's one let `r` stand in the list.
    fn passes(&self, r: &Record) -> bool {
        self.words.pass(&r.text) && (!self.attacker || r.asker == Asker::Attacker)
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
            (Tab::Api, Row::Observed(o)) if o.group.is_none() => Some(record_row::observed(o)),
            (Tab::Findings, Row::Finding(f)) => Some(record_row::finding(f)),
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
                match &change {
                    Change::Upsert(row @ Row::Api(a)) => {
                        self.leaves.insert(row.key(), vec![Leaves::recorded(a)]);
                    }
                    Change::Upsert(row @ Row::Observed(o)) => {
                        self.leaves.insert(row.key(), Leaves::sent(o));
                    }
                    Change::Upsert(_) => {}
                    Change::Removed(key) => {
                        self.leaves.remove(key);
                    }
                }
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
                any |= self.put(
                    key,
                    Some(record_row::endpoint(g, feed, &self.leaves, &self.done)),
                );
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

    /// Its rows, each section's heading before those of its rows that are not folded.
    fn rows(&self) -> Vec<RowView> {
        let mut rows = Vec::new();
        let mut places = self.list.iter().peekable();
        for (s, t) in self.headings() {
            let folded = self.folds().contains(s);
            let said = |p: &Place| &self.records[&p.3].said;
            let one = said(places.peek().expect("a section lists its rows"));
            let mut common = t.common(one);
            if s.site == Site::Checked {
                // Its name says so of each.
                common.retain(|line| *line != record_row::CHECKED);
            }
            rows.push(heading(s, t.passed, &common, folded));
            for p in places.by_ref().take(t.passed).filter(|_| !folded) {
                let own = said(p).iter().map(String::as_str);
                let is_said = |line: &str| {
                    common.contains(&line) || s.site == Site::Checked && line == record_row::CHECKED
                };
                let own: Vec<&str> = own.filter(|line| !is_said(line)).collect();
                let view = self.records[&p.3].view.clone();
                rows.push(RowView {
                    main: called(s, &p.3, &view),
                    sub: own.join(" \u{B7} "),
                    ..view
                });
            }
        }
        rows
    }

    /// Whether the solver of this page has run what it can reach, which what a person does in the page may change.
    pub fn is_done(&mut self, page: u64, is_it: bool) {
        let is_new = match is_it {
            true => self.done.insert(page),
            false => self.done.remove(&page),
        };
        if is_new {
            // The values of a field may be others by that.
            self.seen = 0;
        }
    }

    /// What is offered in the place of a value of the shown request: the values that the field has in the other requests of the endpoint. `may_send`:
    /// whether a form can begin with one that no request has.
    fn offers(&self, shown: &RowKey, may_send: bool) -> impl Fn(Spot<'_>, &str) -> Option<Choices> {
        let of = self.selected.as_ref().and_then(|key| self.records.get(key));
        let own = self.leaves.get(shown).map_or(&[][..], Vec::as_slice);
        // The ways of the nodes of the body, by the request of the row and the node.
        let nodes = own.iter().enumerate().flat_map(|(k, of)| {
            let body = of.all.iter().filter(|leaf| leaf.place.way.part == "body");
            body.map(move |leaf| ((k, leaf.place.at), &leaf.place.way))
        });
        let nodes: HashMap<(usize, usize), &Way> = nodes.collect();
        let members = of.map_or(&[][..], |of| &of.members[..]);
        let requests: Vec<Request<'_>> = { members.iter().enumerate() }
            .filter_map(|(at, key)| Some((at, self.leaves.get(key)?)))
            .flat_map(|(at, all)| all.iter().map(move |of| (at, of)))
            .collect();
        let left = Cell::new(field_values::COMPARED);
        move |spot, text| {
            let is_its = |of: &FieldValues| match spot {
                Spot::Address(name) => of.way.part != "body" && of.name == name,
                Spot::Node(request, at) => nodes.get(&(request, at)) == Some(&&of.way),
            };
            let values = of.map_or(&[][..], |of| &of.values[..]);
            let field = values.iter().position(is_its)?;
            let of = &values[field];
            let all = of.values.iter().enumerate().map(|(k, value)| Choice {
                text: value.text.clone(),
                known: value.known,
                is_shown: value.text == text,
                act: match value.member {
                    Some(member) if members.len() > 1 => Some(Act::Member(member)),
                    Some(_) => None,
                    None => may_send.then_some(Act::With(field, k)),
                },
            });
            let brought = field_values::brings(&requests, of, &left);
            let said = of.values.iter().zip(&brought);
            let said = said.filter(|(of, with)| !with.is_empty() && !of.text.is_empty());
            let said = said.take(Choices::BROUGHT).map(|(value, with)| {
                let with = with.iter().map(|(name, text)| format!("{name} {text}"));
                format!(
                    "with {}: {}",
                    value.text,
                    with.collect::<Vec<_>>().join(", ")
                )
            });
            Choices::of(all.collect(), of.how(&self.done), said.collect())
        }
    }

    /// The other requests to the endpoint the request `shown` stands in, each a line that shows it.
    fn members(&self, shown: &RowKey, feed: &Feed) -> Vec<DetailLine> {
        let of = self.selected.as_ref().and_then(|k| self.records.get(k));
        let members = of.map_or(&[][..], |r| &r.members[..]);
        let mut l = Lines::default();
        if let Some(at) = members.iter().position(|m| m == shown)
            && members.len() > 1
        {
            l.heading(&format!("Form {} of {}", at + 1, members.len()));
            let forms = members.iter().enumerate();
            let forms = forms.filter_map(|(at, key)| Some((at, self.leaves[key].first()?)));
            let forms: Vec<Request<'_>> = forms.collect();
            let (levels, alike) = field_values::apart::levels(&forms, at);
            for level in &levels {
                parted(&mut l, level);
            }
            if !levels.is_empty() && alike.len() > 1 {
                let others = record_row::counted(alike.len() as u64 - 1, "other form");
                l.heading(&format!("{others} with the same words of the page's code"));
            }
            // Those of the same fields are one, which leads to the first of them: each field has the values of them all beside its own.
            let fields = |key: &RowKey| {
                let all = self.leaves[key].iter().flat_map(|of| &of.all);
                all.map(|of| &of.place.way).collect::<BTreeSet<_>>()
            };
            let shown = fields(&members[at]);
            let mut all: Vec<(&str, String, BTreeSet<&Way>, usize, u64)> = Vec::new();
            let says = |m: &RowKey| {
                let (by, row) = match feed.get(m) {
                    Some(Row::Api(a)) => ("the solver's", record_row::api(a)),
                    Some(Row::Observed(o)) => ("the page's", record_row::observed(o)),
                    _ => unreachable!("an endpoint's requests are records and what the page sent"),
                };
                let address = match feed.get(m) {
                    Some(Row::Observed(o)) => record_detail::observed_address(o),
                    _ => row.view.main,
                };
                let mut what = vec![address];
                what.extend(row.view.mark.as_ref().map(record_row::marked));
                what.extend(row.view.reach);
                what.extend(row.said);
                (by, what)
            };
            let own = says(&members[at]).1;
            let others = members.iter().enumerate();
            let others = others.filter(|(k, _)| *k != at && alike.contains(k));
            let others: Vec<_> = others.map(|(k, m)| (k, m, says(m))).collect();
            // What is so of each tells none from another.
            let is_of_all = |line: &String| {
                own.contains(line) && others.iter().all(|(_, _, (_, all))| all.contains(line))
            };
            for (k, m, (by, what)) in &others {
                let (k, by) = (*k, *by);
                let what = what.iter().filter(|line| !is_of_all(line));
                let what: Vec<&str> = what.map(String::as_str).collect();
                let what = what.join(" \u{B7} ");
                let own = fields(m);
                let is_it = |of: &&mut (_, _, _, _, _)| (of.0, &of.1, &of.2) == (by, &what, &own);
                match all.iter_mut().find(is_it) {
                    Some(of) => of.4 += 1,
                    None => all.push((by, what, own, k, 1)),
                }
            }
            for (by, mut what, own, k, count) in all {
                let names = |of: &BTreeSet<&Way>, member: usize| {
                    let own = |leaf: &&Leaf| of.contains(&leaf.place.way);
                    let all = self.leaves[&members[member]].iter().flat_map(|of| &of.all);
                    let mut names: Vec<&str> = Vec::new();
                    for leaf in all.filter(own) {
                        if !names.contains(&&leaf.place.name[..]) {
                            names.push(&leaf.place.name);
                        }
                    }
                    names.join(", ")
                };
                let mut adds = |of: &str| {
                    let between = if what.is_empty() { "" } else { " \u{B7} " };
                    what += &format!("{between}{of}");
                };
                if own == shown {
                    adds("the same fields with other values");
                }
                let sides = [("with", &own, &shown, k), ("without", &shown, &own, at)];
                for (word, one, other, of) in sides {
                    let only: BTreeSet<&Way> = one.difference(other).copied().collect();
                    if !only.is_empty() {
                        adds(&format!("{word} {}", names(&only, of)));
                    }
                }
                let said = match count {
                    1 => what,
                    _ => format!("{what} \u{B7} {count} of these"),
                };
                l.link(&format!("{}, {by}", k + 1), &said, Act::Member(k));
            }
        }
        l.0
    }

    /// Where the values in the selected endpoint's path likely come from, a line each, and the row that each line shows.
    fn lists(&self, list_of: ListOf<'_>) -> (Vec<DetailLine>, Vec<RowKey>) {
        let (mut l, mut rows) = (Lines::default(), Vec::new());
        let Some(RowKey::Group(key) | RowKey::Observed(key)) = &self.selected else {
            return (l.0, rows);
        };
        for (at, part) in key.template.iter().enumerate() {
            let Part::Param { name, .. } = part else {
                continue;
            };
            let Some(list) = list_of(key, at) else {
                continue;
            };
            let keys = [RowKey::Group(list.clone()), RowKey::Observed(list)];
            let Some(row) = keys.into_iter().find(|k| self.records.contains_key(k)) else {
                continue;
            };
            if rows.is_empty() {
                l.heading("Values in the path");
            }
            let said = format!("likely one of GET {}", self.records[&row].view.main);
            l.link(name, &said, Act::List(rows.len()));
            rows.push(row);
        }
        (l.0, rows)
    }

    /// The selected row's detail from `feed`.
    fn detail(
        &self,
        feed: &Feed,
        (speakers, adds): (&[Speaker], Option<Adds>),
        list_of: ListOf<'_>,
    ) -> Option<Detail> {
        if !self.detail {
            return None;
        }
        let key = self.shown().expect("a detail is shown of the selected row");
        let row = feed.get(key);
        let mut lists = Vec::new();
        let send = match (&self.form, row) {
            (Some(_), _) => Some("Send"),
            (None, Some(Row::Api(a))) => SendForm::new(a).map(|_| "Send\u{2026}"),
            // A page's navigation or a file's load is no request its code composes.
            (None, Some(Row::Observed(o))) if o.kind == RequestKind::Call => {
                SendForm::sent(&o.key.method, &o.requests[0]).map(|_| "Send\u{2026}")
            }
            (None, _) => None,
        };
        let lines = match &self.form {
            None => {
                let mut l = self.members(key, feed);
                let (from, rows) = self.lists(list_of);
                l.splice(0..0, from);
                lists = rows;
                let offers = self.offers(key, send.is_some());
                let own = row.map(|r| record_detail::lines(r, self.opened, adds, &offers));
                l.extend(own.unwrap_or_default());
                let of = self.selected.as_ref().and_then(|k| feed.get(k));
                l.splice(0..0, of.map(record_detail::sent).unwrap_or_default());
                l.splice(0..0, of.map(record_detail::guesses).unwrap_or_default());
                l
            }
            Some(form) => {
                let mut l = Lines::default();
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
        let selected = self.selected.iter().chain([key]);
        Some(Detail {
            of: selected.cloned().map(RowRef::Row).collect(),
            title,
            lines,
            lists,
            gone: row.is_none(),
            send,
            form: self.form.is_some(),
            copies: row
                .filter(|_| self.form.is_none())
                .map(|r| {
                    COPY_FORMS
                        .iter()
                        .map(|(f, _)| *f)
                        .filter(|f| record_detail::copy(r, *f, None).is_some())
                        .collect()
                })
                .unwrap_or_default(),
            open: row.is_some_and(|row| poc_steps::to_open(row).is_some()),
            said: self.said.clone(),
            compose: self.form.as_ref().and_then(SendView::composes),
            warning: self.form.as_ref().and_then(SendView::warning),
        })
    }

    /// The panel's state, with a selected row's detail read from `feed`.
    /// `adds`: see `adds`.
    pub fn view(
        &self,
        feed: &Feed,
        (speakers, adds): (&[Speaker], Option<Adds>),
        list_of: ListOf<'_>,
    ) -> PanelState {
        let detail = self.detail(feed, (speakers, adds), list_of);
        // The list stands behind it as it was.
        let rows = match detail {
            Some(_) => Vec::new(),
            None => self.rows(),
        };
        let selected = self.selected.as_ref().and_then(|key| {
            rows.iter()
                .position(|v| matches!(&v.key, RowRef::Row(k) if k == key))
        });
        PanelState {
            sort: (self.tab == Tab::Api).then_some(self.sort),
            attacker: (self.tab == Tab::Api).then_some(self.attacker),
            selected,
            detail,
            ..PanelState::of(self.tab, rows)
        }
    }

    /// The address the person asked to open, of the shown row as it stands in `feed`, with what the page sends there that may change something.
    pub fn take_opened(&mut self, feed: &Feed) -> Option<(String, Option<String>)> {
        let is_asked = std::mem::take(&mut self.open);
        let key = self.shown().filter(|_| is_asked)?;
        poc_steps::to_open(feed.get(key)?)
    }

    /// What "Open it" opens of the detail that is shown, where it has that.
    pub fn opens(&self, feed: &Feed) -> Option<String> {
        let key = self.shown().filter(|_| self.detail)?;
        poc_steps::to_open(feed.get(key)?).map(|of| of.0)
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

    /// What the form asks of the page's solver since this was last asked.
    pub fn take_asks(&mut self) -> Option<Asks> {
        if let Some((of, number)) = self.stops.pop() {
            return Some(Asks::Stops(of, number));
        }
        self.form.as_mut()?.take_asks(&self.answers)
    }

    /// What came of the form's send, if that is the one of this number.
    pub fn sent(&mut self, number: u64, came: Sent) -> bool {
        let form = self.form.as_mut().filter(|of| of.sent == Sent::Out(number));
        let Some(form) = form else {
            return false;
        };
        if let (Some(of), Sent::Replied(reply)) = (form.identity(), &came) {
            self.answers.insert(of, reply.clone());
        }
        form.sent = came;
        true
    }

    /// Goes where the person asked to go from the form since: to the form of the request whose reply the page's code waits for, or back.
    /// Whether it did.
    pub fn goes(&mut self) -> bool {
        let goes = self.form.as_mut().and_then(|form| form.goes.take());
        let needs = match goes {
            None => return false,
            Some(Goes::Back) => {
                let Some((selected, member, form)) = self.waiting.pop() else {
                    return false;
                };
                let mut form = form.answered(&self.answers);
                form.goes_on();
                (self.selected, self.member, self.form) = (Some(selected), member, Some(form));
                return true;
            }
            Some(Goes::Chosen(at, field)) => {
                let of = self.selected.as_ref().and_then(|key| self.records.get(key));
                let member = of.and_then(|of| of.members.get(at)).cloned();
                let Some((member, old)) = member.and_then(|of| Some((of, self.form.take()?)))
                else {
                    return false;
                };
                self.stops.extend(old.leaves());
                (self.member, self.opening) = (Some(member), true);
                self.chosen = Some((old, field));
                return true;
            }
            Some(Goes::To(needs)) => needs,
        };
        let is_it = |key: &&RowKey| matches!(key, RowKey::Record(_, of) if *of == needs);
        let found = self.records.iter().find_map(|(key, of)| {
            let own = is_it(&key).then_some(key);
            let member = of.members.iter().find(is_it).or(own)?;
            Some((key.clone(), member.clone()))
        });
        let (Some((key, member)), Some(selected)) = (found, self.selected.clone()) else {
            return false;
        };
        let form = self.form.take().expect("the person goes from it");
        let waits = (selected, self.member.take(), form);
        self.waiting.push(waits);
        (self.selected, self.member) = (Some(key), Some(member));
        self.opening = true;
        true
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
            Some(Row::Api(a)) => SendForm::new(a).map(|f| {
                let mut v = SendView::new(f, store.seen_in(&key).to_vec()).of(&a.partition);
                v.cookies = record_row::has_cookies(a);
                v
            }),
            // The first of its requests, which a copy takes too.
            Some(Row::Observed(o)) => SendForm::sent(&o.key.method, &o.requests[0]).map(|f| {
                let mut v = SendView::new(f, store.sent_by(&o.key, 0).to_vec());
                v.cookies = o.requests[0].credentialed;
                v
            }),
            _ => None,
        };
        if let Some(form) = form {
            let of = self.selected.as_ref().and_then(|key| self.records.get(key));
            let values = of.map_or(&[][..], |of| &of.values[..]);
            let form = form.answered(&self.answers);
            let form = form.offers(values, &self.done);
            let mut form = match self.chosen.take() {
                Some((old, field)) => form.follows(&old, field),
                None => form,
            };
            if let Some((field, value)) = self.with.take()
                && let Some(of) = values.get(field)
                && let Some(value) = of.values.get(value)
            {
                form.starts_with((of.way.part, &of.name), &value.text);
            }
            self.form = Some(match self.waiting.last() {
                Some(waits) => form.waited_for(&waits.2),
                None => form,
            });
        }
    }

    /// What the browser has beside what the page states of the request whose detail is shown, by the first document that sent it or would.
    pub fn adds(
        &self,
        store: &RecordStore,
        zone: &mut ZoneFetch,
        speakers: &[Speaker],
    ) -> Option<Adds> {
        let key = self
            .shown()
            .filter(|_| self.detail && self.form.is_none())?;
        let (text, of, has_cookies) = match store.feed().get(key)? {
            Row::Api(a) => {
                let has_cookies = record_row::has_cookies(a);
                (RequestText::new(a), store.seen_in(key), has_cookies)
            }
            Row::Observed(o) => {
                let first = &o.requests[0];
                let text = RequestText::observed(&o.key.method, first);
                (text, store.sent_by(&o.key, 0), first.credentialed)
            }
            _ => return None,
        };
        let speaker = &speakers[*of.first()?];
        person_send::adds(zone, speaker, (&text.method, &text.address), has_cookies)
    }

    /// The same where the person asked for a copy since.
    pub fn adds_to_copy(
        &self,
        store: &RecordStore,
        zone: &mut ZoneFetch,
        speakers: &[Speaker],
    ) -> Option<Adds> {
        self.copy?;
        self.adds(store, zone, speakers)
    }

    /// The copy the person asked for put on the clipboard, as the row stands in `feed`: none where they asked for none, and nothing in it where none
    /// came of it.
    pub fn copied(&mut self, feed: &Feed, adds: Option<Adds>) -> Option<Option<Copied>> {
        let (form, key) = (self.copy.take()?, self.shown()?);
        let of = self.selected.as_ref();
        let of = of.and_then(|of| self.records.get(of)).map(|of| {
            let RowView { lead, main, .. } = &of.view;
            format!("{lead} {main}").trim().to_owned()
        });
        let text = feed
            .get(key)
            .and_then(|row| record_detail::copy(row, form, adds));
        let units = text.as_ref().map(|text| text.chars().count());
        let done = text.map(|t| clipboard::write(Selection::Clipboard, Contents::of_text(t)));
        let is_done = matches!(done, Some(Ok(())));
        self.said = match done {
            Some(Ok(())) => "copied".to_owned(),
            Some(Err(why)) => format!("not copied: {why}"),
            None => "not copied: the record is gone".to_owned(),
        };
        Some(
            units
                .zip(of)
                .filter(|_| is_done)
                .map(|(units, of)| Copied { form, units, of }),
        )
    }

    /// Shows the detail of a row that the panel showed.
    fn select(&mut self, key: &RowKey) -> Result<(), String> {
        let Some(record) = self.records.get(key) else {
            return Err("the row the slot showed is no longer in the store".to_owned());
        };
        self.member = record.members.first().cloned();
        self.selected = Some(key.clone());
        self.detail = true;
        Ok(())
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
                    Sort::Asker => Sort::Address,
                    Sort::Address => Sort::Learned,
                    Sort::Learned => Sort::Asker,
                };
                self.rebuild();
            }
            PanelIntent::List if list_shown => {
                return Err("the panel showed the list".to_owned());
            }
            PanelIntent::List if self.form.is_some() => {
                let form = self.form.take();
                self.stops.extend(form.and_then(|of| of.leaves()));
                self.waiting.clear();
            }
            PanelIntent::Compose => {
                let is_offered = seen.detail.as_ref().is_some_and(|d| d.compose.is_some());
                match &mut self.form {
                    Some(form) if is_offered => form.presses_compose(),
                    _ => return Err("the panel offered no composing".to_owned()),
                }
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
            PanelIntent::Line(k) | PanelIntent::Choice(k, _) => {
                let line = seen.detail.as_ref().and_then(|d| d.lines.get(k));
                let act = match intent {
                    PanelIntent::Choice(_, of) => {
                        let choices = line.and_then(|l| l.choices.as_ref());
                        choices.and_then(|all| all.all.get(of)?.act)
                    }
                    _ => line.and_then(|l| l.act),
                };
                match (act, &mut self.form) {
                    (Some(Act::Form(a)), Some(form)) => form.act(a),
                    (Some(Act::EngineRecord), None) => self.opened.engine_record ^= true,
                    (Some(Act::Questions), None) => self.opened.questions ^= true,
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
                    }
                    (Some(Act::With(field, value)), None) => {
                        (self.with, self.opening) = (Some((field, value)), true);
                    }
                    (Some(Act::List(k)), None) => {
                        let of = seen.detail.as_ref().and_then(|d| d.lists.get(k));
                        self.select(of.expect("the line came with its row"))?;
                    }
                    _ => return Err(format!("the line in slot {k} does nothing")),
                }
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
                    }
                    RowRef::Row(key) => self.select(key)?,
                    RowRef::Gap(_) => {
                        return Err(format!("slot {k} showed another list's row"));
                    }
                }
            }
            PanelIntent::Tab(_)
            | PanelIntent::Filter
            | PanelIntent::FilterClear
            | PanelIntent::Switch(_) => {
                unreachable!(
                    "the panel's tabs, its switch and its filter are the session's PanelView's to answer"
                )
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel_state::Field;
    use crate::panel_state::Mark;
    use apiclient_view::endpoint::{
        Answerer, Basis, GroupParam, GroupRow, ObservedRequest, ObservedRow, Operation, Outcome,
        Part, Sender,
    };
    use apiclient_view::identity::{Identity, Kind};
    use apiclient_view::surface::{
        ApiRow, Attacked, AttackerRoots, Cookies, Domain, Example, FindingRow, LeftRequest,
        Location, Param, Provenance, Reached, RecordClass, RequestOf, RequestPart, UrlAuthority,
    };
    use apiclient_view::unknown::{Span, spelled};
    use apiclient_zone::sent_body;
    use apiclient_zone::splits::Splits;

    /// With no endpoint that lists another's values.
    fn view(l: &RecordList, feed: &Feed) -> PanelState {
        l.view(feed, (&[], None), &|_, _| None)
    }

    fn api(digest: u128, address: &str) -> Row {
        Row::Api(Box::new(ApiRow {
            partition: "https://a.test".to_owned(),
            identity: Identity {
                kind: Kind::Endpoint,
                digest,
            },
            kind: RequestKind::Call,
            method: Span::own("GET"),
            address: vec![Span::own(address)],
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
            credentials: vec![Some("include".to_owned())],
            destinations: vec![],
            url_authority: UrlAuthority::Unknown,
            safe_method: true,
            input_class: None,
            params: vec![],
            headers: vec![],
            body: None,
            sightings: 1,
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
                params: vec![],
                observed: vec![],
                sent: Vec::new(),
                split: vec![],
            })));
        }
        feed.upsert(row);
    }

    fn endpoint_of(a: &ApiRow) -> GroupKey {
        let to = Url::parse(a.resolved.as_ref().unwrap_or(&a.partition), None).unwrap();
        GroupKey {
            origin: to.origin().to_string(),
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

    /// The person goes from a request to the one whose reply it has values of, sends that, and is back at the first, which the page makes
    /// again with the reply.
    #[test]
    fn a_request_waits_for_the_reply_of_another() {
        let made = |record| {
            Some(MadeBy {
                page: 1,
                document: 2,
                record,
            })
        };
        let of = |digest, address: &str| {
            let Row::Api(mut row) = api(digest, address) else {
                unreachable!("it is a record of the solver's");
            };
            row.made = made(digest as u32);
            row
        };
        let (token, mut pays) = (of(4, "/token"), of(5, "/pay"));
        let rests_on = RequestOf {
            record: 4,
            row: token.identity,
        };
        let source = "reply 1 to GET https://a.test/token".to_owned();
        pays.replies = vec![(source, rests_on)];
        let mut store = RecordStore::with(Splits::default());
        store.solved(*token, 0);
        store.solved(*pays, 0);
        let mut l = api_list();
        l.fold(store.feed());
        let row = |l: &RecordList, path: &str| {
            let all = view(l, store.feed()).rows;
            let is_it = |row: &RowView| row.main.contains(path);
            all.iter().position(is_it).expect("it is listed")
        };
        let at = row(&l, "/pay");
        l.act(PanelIntent::Row(at), &view(&l, store.feed()))
            .unwrap();
        l.act(PanelIntent::Send, &view(&l, store.feed())).unwrap();
        // The documents that it can speak as are the session's.
        let opens = |l: &mut RecordList| {
            l.open_form(&store);
            l.form_mut().expect("it is open").speakers.clear();
        };
        opens(&mut l);
        let press = |l: &mut RecordList, text: &str| {
            let shown = view(l, store.feed());
            let lines = &shown.detail.as_ref().expect("a form").lines;
            let line = lines.iter().position(|of| of.value.contains(text));
            l.act(PanelIntent::Line(line.expect("the line is there")), &shown)
                .unwrap();
            assert!(l.goes(), "the person goes from the form");
            opens(l);
        };
        press(&mut l, "reply of /token");
        let form = l.form_mut().expect("that one's form is open");
        assert_eq!(form.identity(), Some(rests_on.row));
        form.sent = Sent::Out(1);
        let reply = Reply {
            status: 200,
            url: "https://a.test/token".to_owned(),
            headers: vec![],
            body: b"{}".to_vec(),
        };
        assert!(l.sent(1, Sent::Replied(reply)));
        press(&mut l, "make that one with it");
        let Some(Asks::Composes(of, _, renewed)) = l.take_asks() else {
            panic!("the page makes it again at once");
        };
        assert_eq!((of.record, renewed[0].record), (5, 4));
    }

    /// A field offers the values that it has in all requests of its endpoint. A press on one shows the request with it, and in the Send form it
    /// brings that one's fields along and leaves what the person set.
    #[test]
    fn a_value_of_a_field_leads_to_the_request_with_it() {
        let of = |digest: u32, body: &str| {
            let Row::Api(mut row) = api(digest.into(), "/roles") else {
                unreachable!("it is a record of the solver's");
            };
            row.method = Span::own("POST");
            row.body = Some(sent_body::read(Some("application/json"), body.as_bytes()));
            row.made = Some(MadeBy {
                page: 1,
                document: 2,
                record: digest,
            });
            row.written = ["u1", "owner", "admin"].map(str::to_owned).to_vec();
            *row
        };
        let mut store = RecordStore::with(Splits::default());
        store.solved(of(4, r#"{"user":"u1","role":"owner","transfer":true}"#), 0);
        store.solved(of(5, r#"{"user":"u1","role":"admin"}"#), 0);
        let mut l = api_list();
        l.fold(store.feed());
        let shown = view(&l, store.feed());
        let is_it = |row: &RowView| row.main.contains("/roles");
        let at = shown.rows.iter().position(is_it).expect("it is listed");
        let role = shown.rows[at].fields.iter().find(|of| of.name == "role");
        assert_eq!(role.expect("a field").values, ["owner", "admin"]);
        l.act(PanelIntent::Row(at), &shown).unwrap();
        // The line of the role, and a press on a value of it.
        let role = |l: &RecordList| {
            let shown = view(l, store.feed());
            let lines = &shown.detail.as_ref().expect("a detail").lines;
            // Behind the line that tells the forms apart by it.
            let is_it = |of: &DetailLine| of.label == "role";
            let at = lines.iter().rposition(is_it).expect("it is there");
            (at, lines[at].clone(), shown)
        };
        let press = |l: &mut RecordList, text: &str| {
            let (at, line, shown) = role(l);
            let mut all = line.choices.expect("it has two").all.into_iter();
            let of = all.position(|of| of.text == text).expect("it is offered");
            l.act(PanelIntent::Choice(at, of), &shown).unwrap();
        };
        let (_, line, _) = role(&l);
        let choices = line.choices.expect("it has two");
        assert_eq!((&line.value[..], choices.how), ("owner", "for example"));
        assert_eq!(choices.brings, ["with owner: transfer true"]);
        l.is_done(1, true);
        assert_eq!(role(&l).1.choices.expect("it has two").how, "one of");
        press(&mut l, "admin");
        assert_eq!(role(&l).1.value, "admin");
        l.act(PanelIntent::Send, &view(&l, store.feed())).unwrap();
        let opens = |l: &mut RecordList| {
            l.open_form(&store);
            let form = l.form_mut().expect("it is open");
            form.speakers.clear();
            let filled = form.form.filled().expect("each value is known");
            String::from_utf8(filled.body.expect("a body")).expect("it is JSON")
        };
        assert_eq!(opens(&mut l), r#"{"user":"u1","role":"admin"}"#);
        let form = l.form_mut().expect("it is open");
        form.starts_with(("body", "user"), "u9");
        press(&mut l, "owner");
        assert!(l.goes(), "another request has it");
        let body = r#"{"user":"u9","role":"owner","transfer":true}"#;
        assert_eq!(opens(&mut l), body);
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
                    location: Location::Query,
                    unknown: None,
                    examples: vec![value("b%20c"), value("a")],
                    stands: None,
                    is_optional: false,
                    domain: Domain::default(),
                }],
                headers: vec![("x-key".to_owned(), "k1".to_owned())],
                body: None,
                beside: 0,
                credentialed: true,
                cookies: vec!["session".to_owned()],
                outcome: Outcome::Answered {
                    status: 200,
                    by: Answerer::Server,
                    mime: "application/json".to_owned(),
                },
            }],
        }))
    }

    /// The rows, a heading with its sign and its count.
    fn parts(row: &RowView) -> Vec<String> {
        let said = |field: &Field| {
            let value = field.example.as_deref().unwrap_or("?");
            let among = field.among.map(|(has, of)| format!(" in {has} of {of}"));
            let among = among.unwrap_or_default();
            format!("{} {} = {value}{among}", field.part, field.name)
        };
        row.fields.iter().map(said).collect()
    }

    fn mains(s: &PanelState) -> Vec<String> {
        let main = |r: &RowView| match r.tone {
            RowTone::Heading { folded } => {
                let sign = if folded { "\u{25b8}" } else { "\u{25be}" };
                format!("{sign} {} ({})", r.main, r.lead)
            }
            _ => r.main.clone(),
        };
        s.rows.iter().map(main).collect()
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
            sources: vec!["location.hash".to_owned()],
            poc: "x".to_owned(),
            request,
            input_class: vec![],
            not_asked: if not_asked {
                vec![RequestPart::Path]
            } else {
                vec![]
            },
            is_apart: false,
            is_silent: false,
            is_elsewhere: false,
            attack: Vec::new(),
        }))
    }

    /// A script in a sandbox without the site's origin is proven, and its row says what it does not reach.
    #[test]
    fn a_finding_in_a_sandbox_says_so() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Findings));
        let Row::Finding(mut under) = finding_row(1, None, false) else {
            unreachable!()
        };
        under.is_apart = true;
        feed.upsert(Row::Finding(under));
        feed.upsert(finding_row(2, None, false));
        l.fold(&feed);
        let v = view(&l, &feed);
        assert_eq!(l.count(Section::Proven), (2, 2));
        let says = |row: &&RowView| row.sub.contains("in a sandbox");
        assert_eq!(v.rows.iter().filter(says).count(), 1);
    }

    /// Proven findings stand first, the ones that rest on a claim about the server after the others.
    #[test]
    fn a_finding_that_claims_an_answer_stands_last() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Findings));
        feed.upsert(finding_row(1, None, true));
        feed.upsert(finding_row(2, None, false));
        put(&mut feed, api(3, "/a"));
        l.fold(&feed);
        let v = view(&l, &feed);
        assert_eq!(v.rows.len(), 3, "{:?}", mains(&v));
        assert_eq!((&v.rows[0].main[..], &v.rows[0].lead[..]), ("Proven", "2"));
        assert!(!v.rows[1].sub.contains("the server was not asked"));
        assert!(v.rows[2].sub.starts_with("the server was not asked"));
        assert_eq!(l.count(Section::Proven), (2, 2));
    }

    /// What a run says where an attacker put the text into the source.
    fn reached_through(source: &str, text: &str) -> Attacked {
        Attacked {
            through: vec![(source.to_owned(), text.to_owned())],
            steps: Vec::new(),
            method: "GET".to_owned(),
            url: "https://a.test/chosen".to_owned(),
            body: None,
            length: 0,
            cookies: Cookies::None,
            reached: Reached::default(),
        }
    }

    /// The attacker's filter leaves the requests that an attacker reaches, under what the person typed, and gives the rest back.
    #[test]
    fn what_an_attacker_has_a_part_in_is_a_filter() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        put(&mut feed, api(1, "/plain"));
        let Row::Api(mut a) = api(2, "/chosen") else {
            unreachable!()
        };
        a.attacker = Some(AttackerRoots {
            address: vec!["location.hash".to_owned()],
            headers: vec![],
            body: vec![],
        });
        (a.is_reachable, a.attacked) = (true, Some(reached_through("location.hash", "#x")));
        put(&mut feed, Row::Api(a));
        let Row::Api(mut a) = api(3, "/by-default") else {
            unreachable!()
        };
        (a.is_default, a.attacked) = (true, Some(reached_through("window.name", "x")));
        put(&mut feed, Row::Api(a));
        assert!(l.fold(&feed));
        let v = view(&l, &feed);
        assert_eq!((v.attacker, v.rows.len()), (Some(false), 4));
        l.act(PanelIntent::Attacker, &v).unwrap();
        let v = view(&l, &feed);
        assert_eq!((v.attacker, v.rows.len()), (Some(true), 2));
        let said: Vec<_> = v
            .rows
            .iter()
            .filter_map(|row| row.reach.as_deref())
            .collect();
        assert_eq!(said, ["Attacker reachable, through #x"]);
        let row = &v.rows[1];
        assert!(row.main.contains("/chosen"));
        let by: Vec<_> = row.fields.iter().map(|of| of.attacker.as_deref()).collect();
        assert_eq!(by, [Some("# text")]);
        l.filter(&Words::of("after reachable #x"));
        assert_eq!(view(&l, &feed).rows.len(), 2);
        l.filter(&Words::default());
        l.act(PanelIntent::Attacker, &v).unwrap();
        assert_eq!(view(&l, &feed).rows.len(), 4);
    }

    /// What a visit sends stands behind what an attacker has the page send, and what no input is known to lead to is last, under a heading that says so.
    #[test]
    fn requests_stand_by_who_has_the_page_send_them() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        let mut puts = |digest: u128, address: &str, change: &dyn Fn(&mut ApiRow)| {
            let Row::Api(mut a) = api(digest, address) else {
                unreachable!()
            };
            change(&mut a);
            put(&mut feed, Row::Api(a));
        };
        puts(1, "/a", &|a| a.provenance = Provenance::Forced);
        puts(2, "/b", &|a| a.provenance = Provenance::Derived);
        puts(3, "/c", &|a| a.is_default = true);
        puts(4, "/d", &|a| {
            (a.is_reachable, a.attacked) = (true, Some(reached_through("window.name", "x")));
        });
        l.fold(&feed);
        let v = view(&l, &feed);
        let checked = "\u{25be} Requests behind a check (1)";
        assert_eq!(mains(&v)[1..], ["/d", "/c", "/b", checked, "/a"]);
        assert_eq!(v.rows[5].sub, "with cookies", "its heading says the rest");
        l.act(PanelIntent::Sort, &v).unwrap();
        let by_address = ["/b", "/c", "/d", checked, "/a"];
        assert_eq!(mains(&view(&l, &feed))[1..], by_address);
    }

    /// Rows sort by address, or in the order learned; a replaced row keeps its place in that order, and a removed one
    /// leaves the list.
    #[test]
    fn requests_sort_and_fold_from_the_feed() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        for (d, a) in [(1, "/c"), (2, "/a"), (3, "/b")] {
            put(&mut feed, api(d, a));
        }
        let Row::Api(mut bare) = api(4, "/") else {
            unreachable!()
        };
        bare.provenance = Provenance::Forced;
        put(&mut feed, Row::Api(bare));
        assert!(l.fold(&feed));
        assert!(!l.fold(&feed), "an unchanged feed is no change");
        let shown = view(&l, &feed);
        assert_eq!(
            mains(&shown)[1..],
            [
                "/a",
                "/b",
                "/c",
                "\u{25be} Requests behind a check (1)",
                "/"
            ],
            "what names nothing is last"
        );
        gone(&mut feed, api(4, "/"));
        l.act(PanelIntent::Sort, &shown).unwrap();
        l.act(PanelIntent::Sort, &view(&l, &feed)).unwrap();
        put(&mut feed, api(1, "/z"));
        gone(&mut feed, api(2, "/a"));
        l.fold(&feed);
        assert_eq!(mains(&view(&l, &feed))[1..], ["/z", "/b"]);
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
        post.method = Span::own("POST");
        post.credentials = vec![None];
        put(&mut feed, Row::Api(post));
        l.fold(&feed);
        for (words, left) in [
            ("ORDERS post", &["/orders"][..]),
            ("credentials include", &["/users"]),
            ("nothing-like-it", &[]),
        ] {
            l.filter(&Words::of(words));
            let v = view(&l, &feed);
            assert_eq!(mains(&v).get(1..).unwrap_or_default(), left, "{words}");
        }
        assert_eq!(view(&l, &feed).rows.len(), 0);
        l.filter(&Words::default());
        let shown = view(&l, &feed);
        l.act(PanelIntent::Row(0), &shown).unwrap();
        assert_eq!(view(&l, &feed).rows.len(), 1);
        l.filter(&Words::of("users"));
        assert_eq!(
            view(&l, &feed).rows.len(),
            2,
            "a filter looks into a folded section"
        );
        l.filter(&Words::default());
        assert_eq!(view(&l, &feed).rows.len(), 1, "which stays folded");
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
        let shown = view(&l, &feed);
        assert_eq!(
            mains(&shown)[1..],
            [
                "/orders",
                "/orders",
                "\u{25b8} Pages (1)",
                "\u{25b8} Files (1)"
            ]
        );
        assert_eq!(shown.rows[1].sub, "3 times");
        assert_eq!(parts(&shown.rows[1]), ["query q = b c"]);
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
        (id.name, id.location) = ("users id".to_owned(), Location::Path);
        q.insert(0, id);
        let many = record_detail::observed_address(&users);
        assert_eq!(many, "/users/<user id>?q=b%20c", "it held several values");
        users.requests[0].params[0].examples.truncate(1);
        let one = record_detail::observed_address(&users);
        assert_eq!(one, "/users/b%20c?q=b%20c", "and here one");
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let d = view(&l, &feed).detail.expect("the detail is shown");
        assert_eq!(
            (d.title.as_str(), d.send),
            ("GET /orders?q=b%20c", Some("Send\u{2026}"))
        );
        let has = |label: &str, value: &str| {
            let line = d.lines.iter().find(|l| l.label == label);
            assert_eq!(line.map(|l| l.value.as_str()), Some(value), "{label}");
        };
        has("GET", "https://a.test/orders?q=b%20c");
        let q = d.lines.iter().find(|line| line.label == "q");
        let q = q
            .and_then(|line| line.choices.as_ref())
            .expect("it had two");
        let texts = q.all.iter().map(|of| (&of.text[..], of.is_shown));
        let texts: Vec<_> = texts.collect();
        assert_eq!(
            texts,
            [("b c", true), ("a", false)],
            "the last value and an earlier one"
        );
        has("status", "200");
        has("cookies", "session");
        let copied = record_detail::copy(&sent(RequestKind::Call, "orders"), CopyForm::Curl, None);
        assert_eq!(
            copied.as_deref(),
            Some("curl --globoff 'https://a.test/orders?q=b%20c' \\\n  -H 'x-key: k1'")
        );
    }

    /// A part of an endpoint's path goes to the endpoint that likely lists its values.
    #[test]
    fn a_value_in_a_path_goes_to_its_list() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        let Row::Observed(mut dags) = sent(RequestKind::Call, "dags") else {
            unreachable!()
        };
        let mut dag = dags.clone();
        dag.key.template.push(Part::Param {
            before: String::new(),
            behind: String::new(),
            name: "dag".to_owned(),
            basis: Basis::Likely,
        });
        dags.key.template = vec![Part::Literal("dags".to_owned())];
        let list = dags.key.clone();
        feed.upsert(Row::Observed(dags));
        feed.upsert(Row::Observed(dag));
        l.fold(&feed);
        let list_of = |_: &GroupKey, at: usize| (at > 0).then(|| list.clone());
        let shown = l.view(&feed, (&[], None), &list_of);
        let is_dag = |row: &RowView| matches!(&row.key, RowRef::Row(RowKey::Observed(k)) if k.template.len() > 1);
        let at = shown.rows.iter().position(is_dag).expect("it is listed");
        l.act(PanelIntent::Row(at), &shown).unwrap();
        let shown = l.view(&feed, (&[], None), &list_of);
        let d = shown.detail.as_ref().expect("the detail is shown");
        let said = |line: &DetailLine| (line.label.clone(), line.value.clone());
        let at = d
            .lines
            .iter()
            .position(|line| line.act == Some(Act::List(0)));
        let at = at.expect("it has a list");
        let wanted = ("dag".to_owned(), "likely one of GET /dags".to_owned());
        assert_eq!(said(&d.lines[at]), wanted);
        l.act(PanelIntent::Line(at), &shown).unwrap();
        assert_eq!(l.selected, Some(RowKey::Observed(list.clone())));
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
                params: vec![],
                observed,
                sent: Vec::new(),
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
        let shown = view(&l, &feed);
        assert_eq!(mains(&shown)[1..], ["/orders"], "a row over them all");
        assert_eq!(parts(&shown.rows[1]), ["query q = b c in 1 of 3"]);
        assert_eq!(l.count(Section::Requests), (1, 1));
        assert_eq!(
            shown.rows[1].sub, "3 times \u{B7} with cookies \u{B7} 3 forms",
            "the two records that read the same are one of its requests"
        );
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = view(&l, &feed);
        let d = shown.detail.clone().expect("the detail is shown");
        assert_eq!(d.title, "GET /orders?q=b%20c");
        assert_eq!(d.lines[0].label, "Form 1 of 3");
        l.act(PanelIntent::Line(2), &shown).unwrap();
        let d = view(&l, &feed).detail.expect("the detail is shown");
        assert_eq!(
            (d.title.as_str(), d.lines[1].label.as_str()),
            ("GET /orders/", "1, the page's")
        );

        feed.remove(&RowKey::Group(one.key.clone()));
        feed.upsert(Row::Group(Box::new(group("orders ", &[3], vec![]))));
        feed.upsert(Row::Group(Box::new(group("orders  ", &[1, 2], vec![]))));
        page.group = None;
        feed.upsert(Row::Observed(page));
        l.fold(&feed);
        let shown = view(&l, &feed);
        assert_eq!(
            shown.detail.as_ref().expect("still shown").title,
            "GET /orders/"
        );
        l.act(PanelIntent::List, &shown).unwrap();
        let shown = view(&l, &feed);
        assert_eq!(mains(&shown)[1..], ["/orders", "/orders", "/orders/"]);
        assert_eq!(shown.selected, Some(3), "the row that holds the request");
        let is_sent = |row: &RowView| matches!(row.mark, Some(Mark::Sent(..)));
        let sent: Vec<bool> = shown.rows[1..].iter().map(is_sent).collect();
        assert_eq!(
            sent.iter().filter(|of| **of).count(),
            1,
            "unforced records are no word of a send: {sent:?}"
        );
        assert_eq!(l.count(Section::Requests), (3, 3));
    }

    /// A row has the fields of all forms of its request, each once, and says of how many forms one is; what the zone held back was not sent.
    #[test]
    fn an_endpoint_has_the_fields_of_all_forms() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        let named = |number: u128, names: &[&str]| {
            let Row::Api(mut a) = api(number, "/login") else {
                unreachable!()
            };
            a.strays = number as u32;
            a.params = names
                .iter()
                .map(|name| Param {
                    name: (*name).to_owned(),
                    location: Location::Query,
                    unknown: None,
                    examples: vec![Example {
                        text: number.to_string(),
                        provenance: Provenance::Derived,
                    }],
                    stands: None,
                    is_optional: false,
                    domain: Domain::default(),
                })
                .collect();
            a.params.sort_by(|a, b| a.name.cmp(&b.name));
            a
        };
        let all = [
            named(1, &["filter%5Bemail%5D", "mode"]),
            named(2, &["mode"]),
            named(3, &["a", "b"]),
        ];
        let group = GroupRow {
            key: endpoint_of(&all[0]),
            kind: RequestKind::Call,
            records: all
                .iter()
                .map(|a| (a.partition.clone(), a.identity))
                .collect(),
            grades: [3, 0, 0],
            params: vec![],
            observed: vec![],
            sent: Vec::new(),
            split: vec![],
        };
        all.into_iter().for_each(|a| feed.upsert(Row::Api(a)));
        feed.upsert(Row::Group(Box::new(group)));
        feed.upsert(sent(RequestKind::Call, "held"));
        l.fold(&feed);
        let shown = view(&l, &feed);
        assert_eq!(
            parts(&shown.rows[2]),
            [
                "query mode = 1 in 2 of 3",
                "query filter[email] = 1 in 1 of 3",
                "query a = 3 in 1 of 3",
                "query b = 3 in 1 of 3"
            ]
        );
        assert!(shown.rows[2].sub.ends_with("3 forms"));
    }

    /// The page's own site's requests stand first and those of all others under a heading of their own, by the registrable
    /// domain, and all of them count as requests; where the person moves on to another site, that one's stand first.
    #[test]
    fn requests_stand_by_the_site_they_go_to() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        for (d, a) in [
            (1, "https://x.example.co.uk/1"),
            (2, "https://api.a.test/2"),
            (3, "https://example.co.uk/3"),
            (4, "https://b.test/4"),
            (5, "https://c.test/5"),
        ] {
            let Row::Api(mut a) = api(d, a) else {
                unreachable!()
            };
            a.resolved = Some(spelled(&a.address));
            if d == 5 {
                // A frame of that server's asks it, which its row says too.
                a.partition = "https://c.test".to_owned();
            }
            put(&mut feed, Row::Api(a));
        }
        l.fold(&feed);
        let shown = view(&l, &feed);
        assert_eq!(
            mains(&shown),
            [
                "\u{25be} Requests (1)",
                "https://api.a.test/2",
                "\u{25be} Requests to other sites (4)",
                "https://b.test/4",
                "https://c.test/5",
                "https://example.co.uk/3",
                "https://x.example.co.uk/1",
            ]
        );
        assert_eq!(l.count(Section::Requests), (5, 5));
        l.act(PanelIntent::Row(2), &shown).unwrap();
        assert_eq!(view(&l, &feed).rows.len(), 3);
        assert!(!l.on_page("https://a.test/other"));
        assert!(l.on_page("https://b.test/"));
        let shown = view(&l, &feed);
        assert_eq!(
            mains(&shown)[1..3],
            ["https://b.test/4", "\u{25b8} Requests to other sites (4)"]
        );
        assert_eq!(l.count(Section::Requests), (5, 5));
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
            params: vec![],
            observed: vec![],
            sent: Vec::new(),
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
        let shown = view(&l, &feed);
        assert_eq!(
            mains(&shown)[1..],
            ["/gql GetCart", "/gql query 01234567\u{2026}"]
        );
        l.act(PanelIntent::Row(1), &shown).unwrap();
        feed.remove(&RowKey::Group(cart.key));
        l.fold(&feed);
        let shown = view(&l, &feed);
        let d = shown.detail.as_ref().expect("the request is still shown");
        assert_eq!(d.title, "GET /gql query 01234567\u{2026}");
        // What changes in the record reaches the row that is left.
        let mut again = a;
        again.provenance = Provenance::Forced;
        feed.upsert(Row::Api(again));
        l.fold(&feed);
        l.act(PanelIntent::List, &shown).unwrap();
        let shown = view(&l, &feed);
        assert_eq!(mains(&shown)[1..], ["/gql query 01234567\u{2026}"]);
        assert_eq!(shown.rows[1].mark, Some(panel_state::Mark::NotYet));
        assert_eq!(shown.rows[1].sub, "with cookies");
    }

    /// A row says who had its request sent, the page before the person and the person before the solver, and what came back. The detail has the others.
    #[test]
    fn a_row_says_who_sent_it() {
        use apiclient_view::endpoint::Sent;
        let (mut feed, mut l) = (Feed::default(), api_list());
        let row = api(1, "/cart");
        let Row::Api(a) = &row else { unreachable!() };
        let key = RowKey::Group(endpoint_of(a));
        put(&mut feed, row);
        let says = |by, status| Sent {
            by,
            outcome: Outcome::Answered {
                status,
                by: Answerer::Server,
                mime: "application/json".to_owned(),
            },
            at: 1,
        };
        let failed = Sent {
            outcome: Outcome::NetworkError("it was reset".to_owned()),
            ..says(Sender::Solver, 0)
        };
        let kept = Sent {
            outcome: Outcome::Unsent("it is on your network".to_owned()),
            ..says(Sender::Solver, 0)
        };
        let cases = [
            (vec![], "not sent yet"),
            (vec![kept], "not sent yet"),
            (vec![failed], "the solver sent it, no answer"),
            (
                vec![says(Sender::Person, 201), says(Sender::Solver, 200)],
                "you sent it, 201",
            ),
        ];
        for (sent, wanted) in cases {
            feed.edit(&key, |row| {
                let Row::Group(g) = row else { unreachable!() };
                g.sent = sent.clone();
            });
            l.fold(&feed);
            let mark = view(&l, &feed).rows[1].mark.clone().expect("a request");
            assert_eq!(record_row::marked(&mark), wanted);
        }
        let shown = view(&l, &feed);
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let lines = view(&l, &feed).detail.expect("it is open").lines;
        let said = format!("{lines:?}");
        assert!(said.contains("the solver sent it") && said.contains("200, application/json"));
    }

    /// Of the requests of an endpoint the first is the one whose path went on with what the visit held.
    #[test]
    fn the_visits_own_texts_come_first() {
        let mut feed = Feed::default();
        let rows = [(1, 2), (2, 1)].map(|(number, strays)| {
            let Row::Api(mut a) = api(number, &format!("/r?{number}")) else {
                unreachable!()
            };
            a.strays = strays;
            feed.upsert(Row::Api(a.clone()));
            a
        });
        let g = GroupRow {
            key: endpoint_of(&rows[0]),
            kind: RequestKind::Call,
            records: rows
                .iter()
                .map(|a| (a.partition.clone(), a.identity))
                .collect(),
            grades: [2, 0, 0],
            params: vec![],
            observed: vec![],
            sent: Vec::new(),
            split: vec![],
        };
        let leaves = { rows.iter() }
            .map(|a| (Row::Api(a.clone()).key(), vec![Leaves::recorded(a)]))
            .collect();
        let first = record_row::endpoint(&g, &feed, &leaves, &HashSet::new())
            .members
            .swap_remove(0);
        let nearer = RowKey::Record(rows[1].partition.clone(), rows[1].identity);
        assert_eq!(first, nearer);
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
            params: vec![GroupParam {
                name: "y id".to_owned(),
                basis: Basis::Likely,
                distinct: 3,
                values: vec!["2024".to_owned(), "2025".to_owned()],
            }],
            observed: vec![],
            sent: Vec::new(),
            split: vec![],
        };
        feed.upsert(Row::Api(a));
        feed.upsert(Row::Group(Box::new(g.clone())));
        l.fold(&feed);
        let shown = view(&l, &feed);
        assert_eq!(mains(&shown)[1..], ["/y/2024/7 Wins"]);
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = view(&l, &feed);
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
        let shown = view(&l, &feed);
        assert!(shown.detail.is_none(), "the list shows what the split made");
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = view(&l, &feed);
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
        let shown = view(&l, &feed);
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
        assert_eq!(view(&l, &feed).rows.len(), 7);
        l.filter(&Words::of("home"));
        let shown = view(&l, &feed);
        assert_eq!(mains(&shown), ["\u{25be} Pages (1)", "/home"]);
        l.act(PanelIntent::Row(0), &shown).unwrap();
        assert_eq!(view(&l, &feed).rows.len(), 1);
        l.filter(&Words::default());
        assert_eq!(view(&l, &feed).rows.len(), 7);
        l.filter(&Words::of("home"));
        assert_eq!(view(&l, &feed).rows.len(), 2);
    }

    /// What a section's rows all say stands once, in its heading, and follows the filter and the feed.
    #[test]
    fn a_heading_says_what_all_its_rows_say() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Findings));
        for d in 0..20 {
            feed.upsert(finding_row(d, None, d >= 10));
        }
        l.fold(&feed);
        assert_eq!(view(&l, &feed).rows.len(), 21);
        l.folded[0].insert(all_of(Section::Proven));
        assert_eq!(view(&l, &feed).rows.len(), 1);
        l.folded[0].clear();
        let sub = |l: &RecordList, k: usize| view(l, &feed).rows[k].sub.clone();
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
        assert_eq!(view(&l, &feed).rows[1].sub, link, "one row says its own");
    }

    #[test]
    fn what_the_panel_did_not_offer_is_refused() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        put(&mut feed, api(1, "/c"));
        l.fold(&feed);
        let shown = view(&l, &feed);
        assert!(
            l.act(PanelIntent::Row(2), &shown).is_err(),
            "there is no such row"
        );
        assert!(l.act(PanelIntent::List, &shown).is_err());
        assert!(l.act(PanelIntent::Send, &shown).is_err());
    }

    /// A row opens its record's detail in place of the list; the engine's record opens below it, and the detail refuses the list's intents, says when its record has gone, and goes back to the list with the record still selected.
    #[test]
    fn a_records_detail() {
        let (mut feed, mut l) = (Feed::default(), api_list());
        put(&mut feed, api(1, "/s"));
        l.fold(&feed);
        let shown = view(&l, &feed);
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = view(&l, &feed);
        let d = shown.detail.clone().expect("the detail is shown");
        assert_eq!((d.title.as_str(), d.gone), ("GET /s", false));
        let last = view(&l, &feed).detail.unwrap().lines.len() - 1;
        let whole = view(&l, &feed);
        assert!(
            whole.detail.as_ref().unwrap().lines[last]
                .label
                .contains("Engine record")
        );
        l.act(PanelIntent::Line(last), &whole).unwrap();
        let shown = view(&l, &feed);
        let d = shown.detail.clone().expect("the detail is shown");
        assert!(d.lines.len() > last + 1, "the engine's record is open");
        assert!(l.act(PanelIntent::Sort, &shown).is_err());
        gone(&mut feed, api(1, "/s"));
        l.fold(&feed);
        let shown = view(&l, &feed);
        assert!(shown.detail.as_ref().unwrap().gone);
        l.act(PanelIntent::List, &shown).unwrap();
        assert_eq!(view(&l, &feed).detail, None);
    }

    /// A request finding says where the request goes and what chose it.
    #[test]
    fn a_request_finding_lists_its_request() {
        let (mut feed, mut l) = (Feed::default(), RecordList::new(Tab::Findings));
        let left = LeftRequest {
            method: "POST".to_owned(),
            url: "https://attacker.test/x".to_owned(),
            credentials: "include",
        };
        feed.upsert(finding_row(1, Some(left), false));
        l.fold(&feed);
        let row = &view(&l, &feed).rows[1];
        assert!(row.main.contains("the text after # in the page's address"));
        assert!(row.sub.starts_with("POST https://attacker.test/x"));
    }
}
