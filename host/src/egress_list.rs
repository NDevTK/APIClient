//! The solver panel's Not sent list as the zone keeps it: a line for each endpoint that the egress decision kept requests from, with what the API
//! list says of it. First stand those of which the person knows nothing yet, then those that the page itself sent something to, whatever any of
//! them is for, and then what is no endpoint: the files of the page. The detail has each reason with the grant at the origin that releases what it kept, as the policy itself computes it on a copy
//! with the grant added (fetch.rs's ZoneFetch::grant), and a control that asks the zone to confirm that grant. What was refused is a
//! recorded request, never the observed world's passive traffic.

use std::collections::{BTreeMap, BTreeSet};

use apiclient_view::surface::{Change, RefusedRow, Row, RowKey};
use apiclient_zone::record_store::RecordStore;

use crate::fetch::Grant;
use crate::panel_state::{
    Count, Detail, PanelIntent, PanelState, Refusal, RefusedAt, RowRef, RowTone, RowView, Section,
    Tab,
};
use crate::person_send::stripped;
use crate::plain_words;
use crate::record_detail::{Act, DetailLine, Lines};
use crate::record_list::RecordList;
use crate::record_row::{Asker, COOKIES, counted};
use crate::text_filter::Words;

/// The policy's grant that releases what a signal value refused at an origin.
pub type Grants<'a> = &'a dyn Fn(&str, &str, &str) -> Grant;

/// The order of the list.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Stands {
    New,
    Known,
    File,
}

/// An endpoint, by those of its requests that were refused, each of one reason.
#[derive(Debug)]
struct Line {
    of: Vec<u64>,
    /// Its `sub` says why it was not sent and whether it goes with cookies only where that is not what the list says above its rows.
    view: RowView,
    whys: String,
    has_cookies: bool,
    /// What the text filter reads, in lower case.
    text: String,
}

#[derive(Debug, Default)]
pub struct EgressList {
    /// The feed revision folded.
    seen: u64,
    /// By the zone's order.
    refused: BTreeMap<u64, RefusedRow>,
    /// In the order in which they are listed.
    lines: Vec<Line>,
    /// See `PanelState::above`.
    above: String,
    words: Words,
    /// The endpoint whose detail is shown, by the first of its refused requests.
    detail: Option<u64>,
    /// Whether the person has a detail's engine record opened.
    engine_record: bool,
    /// The reason whose grant the person asked the zone to confirm, until the session takes it.
    asked: Option<Refusal>,
}

fn reason(r: &RefusedRow) -> Refusal {
    (r.origin.clone(), r.signal.clone(), r.value.clone())
}

/// What the most of these are.
fn most<T: Ord>(all: impl Iterator<Item = T>) -> Option<T> {
    let mut counts: BTreeMap<T, usize> = BTreeMap::new();
    all.for_each(|of| *counts.entry(of).or_default() += 1);
    let most = counts.into_iter().max_by_key(|(_, count)| *count)?;
    Some(most.0)
}

/// The address that it stands for, without a query.
fn address(r: &RefusedRow) -> &str {
    r.url.split(['?', '#']).next().expect("a first part")
}

impl EgressList {
    /// The feed's changes since the last fold folded in, behind those of `api`; whether any was there.
    pub fn fold(&mut self, store: &RecordStore, api: &RecordList) -> bool {
        let feed = store.feed();
        if feed.revision() == self.seen {
            return false;
        }
        for change in feed.changes_since(self.seen) {
            match change {
                Change::Upsert(Row::Refused(r)) => _ = self.refused.insert(r.seq, *r),
                Change::Removed(RowKey::Refused(seq)) => _ = self.refused.remove(&seq),
                Change::Upsert(_) | Change::Removed(_) => {}
            }
        }
        self.seen = feed.revision();
        let mut all: BTreeMap<String, (RefusedAt, Vec<u64>)> = BTreeMap::new();
        for (seq, r) in &self.refused {
            let mut at = store.endpoints_at(&r.method, address(r));
            let one = at
                .pop()
                .filter(|key| at.is_empty() && api.endpoint(key).is_some());
            let (name, at) = match one {
                Some(key) => (key.to_string(), RefusedAt::Endpoint(key)),
                None => {
                    let (method, address) = (r.method.clone(), address(r).to_owned());
                    let name = format!("{method} {address}");
                    (name, RefusedAt::Address(method, address))
                }
            };
            let line = all.entry(name).or_insert_with(|| (at, Vec::new()));
            line.1.push(*seq);
        }
        let lines = all.into_iter().map(|(name, (at, of))| {
            let record = match &at {
                RefusedAt::Endpoint(key) => api.endpoint(key),
                RefusedAt::Address(..) => None,
            };
            let first = &self.refused[&of[0]];
            let stands = match record {
                Some(record) if record.section == Section::Assets => Stands::File,
                Some(record) if record.asker == Asker::Page => Stands::Known,
                None if store.endpoints_at(&first.method, address(first)).is_empty() => {
                    Stands::File
                }
                _ => Stands::New,
            };
            ((stands, name), self.line(at, of, api))
        });
        let lines: BTreeMap<(Stands, String), Line> = lines.collect();
        self.lines = lines.into_values().collect();
        self.says_above();
        true
    }

    /// What holds for the most of the lines stands above them.
    fn says_above(&mut self) {
        let whys = most(self.lines.iter().map(|line| line.whys.clone()));
        let has_cookies = most(self.lines.iter().map(|line| line.has_cookies));
        let (Some(whys), Some(has_cookies)) = (whys, has_cookies) else {
            return self.above.clear();
        };
        let with = |has_cookies: bool| if has_cookies { "with" } else { "without" };
        for line in &mut self.lines {
            let cookies = format!("{} cookies", with(line.has_cookies));
            let why = format!("not sent: {}", line.whys);
            let own = [line.view.sub.clone()].into_iter();
            let own = own.chain((line.has_cookies != has_cookies).then_some(cookies));
            let own = own.chain((line.whys != whys).then_some(why));
            let own: Vec<String> = own.filter(|of| !of.is_empty()).collect();
            line.view.sub = own.join(" \u{B7} ");
        }
        self.above = format!(
            "Not sent: {whys}. Each would go {} cookies. A line says where that is different.",
            with(has_cookies)
        );
    }

    fn line(&self, at: RefusedAt, of: Vec<u64>, api: &RecordList) -> Line {
        let first = &self.refused[&of[0]];
        let record = match &at {
            RefusedAt::Endpoint(key) => api.endpoint(key),
            RefusedAt::Address(..) => None,
        };
        let whys = of.iter().map(|seq| &self.refused[seq]);
        let whys = whys.map(|r| plain_words::refusal(&r.signal, &r.value));
        let whys: BTreeSet<String> = whys.collect();
        let whys = whys.into_iter().collect::<Vec<_>>().join("; ");
        let said = record.iter().flat_map(|record| &record.said);
        let sub: Vec<&str> = said
            .map(String::as_str)
            .filter(|of| *of != COOKIES)
            .collect();
        let own = of.iter().flat_map(|seq| &self.refused[seq].witnesses);
        let has_cookies = { own }.any(|way| way.signals.split(' ').any(|of| of == "cookies=yes"));
        let main = match record.map(|record| &record.view.main) {
            Some(path) if path.starts_with('/') => format!("{}{path}", first.origin),
            Some(whole) => whole.clone(),
            None => address(first).to_owned(),
        };
        let mut text = record.map_or(String::new(), |record| record.text.clone());
        for r in of.iter().map(|seq| &self.refused[seq]) {
            let own = format!("\n{} {} {}={}", r.method, r.url, r.signal, r.value);
            text += &own.to_lowercase();
        }
        text += &whys.to_lowercase();
        Line {
            of,
            view: RowView {
                fields: record.map_or(Vec::new(), |record| record.view.fields.clone()),
                reach: record.and_then(|record| record.view.reach.clone()),
                key: RowRef::Refused(at),
                lead: first.method.clone(),
                main,
                sub: sub.join(" \u{B7} "),
                mark: None,
                tone: RowTone::Plain,
            },
            whys,
            has_cookies,
            text,
        }
    }

    pub fn filter(&mut self, words: &Words) {
        if self.words != *words {
            self.words = words.clone();
        }
    }

    /// How many endpoints the list holds, and how many of them the filter passes.
    pub fn count(&self) -> Count {
        (self.lines.len(), self.passing().count())
    }

    fn passing(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter().filter(|line| self.words.pass(&line.text))
    }

    /// The reason whose grant the person asked to confirm, taken.
    pub fn take_asked(&mut self) -> Option<Refusal> {
        self.asked.take()
    }

    /// What was kept from the endpoint, and what each grant would send: that of the first reason that one releases is offered.
    fn detail_lines(&self, of: &[u64], grants: Grants<'_>) -> (Vec<DetailLine>, Option<Refusal>) {
        let mut l = Lines::default();
        let rows: Vec<&RefusedRow> = of.iter().map(|seq| &self.refused[seq]).collect();
        let mut offered = None;
        l.heading("Not sent");
        for r in &rows {
            l.field("why", &plain_words::refusal(&r.signal, &r.value));
            l.field("address", address(r));
            l.field("wanted", &counted(r.sightings, "time"));
            // The pages that asked, each once.
            let pages = r.witnesses.iter().filter_map(|w| w.requester.as_ref());
            let pages: BTreeSet<&str> = pages.map(|(url, _)| stripped(url)).collect();
            for page in pages {
                l.field("by", page);
            }
        }
        let mut permits = Vec::new();
        let mut asked = BTreeSet::new();
        for r in rows.iter().filter(|r| asked.insert(reason(r))) {
            let grant = grants(&r.origin, &r.signal, &r.value);
            l.heading("If you allow it");
            l.field("where", &r.origin);
            let (words, released) = match grant {
                Grant::None(why) => {
                    l.field("", &format!("no permission sends it: {why}"));
                    continue;
                }
                Grant::Releases { permits, released } => (permits, released),
            };
            offered = offered.or(Some(reason(r)));
            let ways = |seq: u64| {
                let own = released.iter().find(|(of, _)| *of == seq);
                own.map_or(0, |(_, ways)| ways.len())
            };
            for own in rows.iter().filter(|own| reason(own) == reason(r)) {
                let all = own.witnesses.len();
                let after = match ways(own.seq) {
                    0 => "still not sent, for another reason".to_owned(),
                    n if n == all => "sent".to_owned(),
                    n => format!("sent {n} of the {all} ways it was asked"),
                };
                l.field("this", &after);
            }
            for (seq, _) in released.iter().filter(|(seq, _)| !of.contains(seq)) {
                if let Some(other) = self.refused.get(seq) {
                    l.field(
                        "also sends",
                        &format!("{} {}", other.method, address(other)),
                    );
                }
            }
            l.field(
                "and later",
                "requests of the same kind there, not every request",
            );
            permits.extend(words.iter().map(|(s, v)| format!("{s}={v}")));
        }
        l.engine_record();
        if !permits.is_empty() {
            l.field("permits", &permits.join(" "));
        }
        for r in rows {
            l.field("refused by", &format!("{}={}", r.signal, r.value));
            for (i, w) in r.witnesses.iter().enumerate() {
                l.heading(&format!("{} {}, way {}", r.method, r.url, i + 1));
                l.field("signals", &w.signals);
                let hop = if w.redirect { ", a redirect's hop" } else { "" };
                l.field("asked as", &format!("{} {}{hop}", w.destination, w.leg));
                if let Some((url, origin)) = &w.requester {
                    l.field("first by", &format!("{url} ({origin})"));
                }
            }
        }
        (l.folded(self.engine_record), offered)
    }

    /// The panel's state with an endpoint's detail stating the grants that `grants` answers for it.
    pub fn view(&self, grants: Grants<'_>) -> PanelState {
        let rows: Vec<RowView> = self.passing().map(|line| line.view.clone()).collect();
        let detail = self.detail.map(|seq| {
            let line = self.lines.iter().find(|line| line.of.contains(&seq));
            let (lines, grant) = line.map_or((Vec::new(), None), |line| {
                self.detail_lines(&line.of, grants)
            });
            Detail {
                of: line.iter().map(|line| line.view.key.clone()).collect(),
                title: line.map_or("It is gone".to_owned(), |line| {
                    format!("Not sent: {} {}", line.view.lead, line.view.main)
                }),
                lines,
                gone: line.is_none(),
                grant,
                copies: Vec::new(),
                lists: Vec::new(),
                send: None,
                compose: None,
                form: false,
                open: false,
                said: String::new(),
                warning: None,
            }
        });
        PanelState {
            detail,
            above: self.above.clone(),
            ..PanelState::of(Tab::NotSent, rows)
        }
    }

    /// The person's `intent` on the Not sent list that showed `seen`, validated against it.
    pub fn act(&mut self, intent: PanelIntent, seen: &PanelState) -> Result<(), String> {
        let list_shown = seen.detail.is_none();
        match intent {
            PanelIntent::Row(k) if list_shown => {
                let key = seen.rows.get(k).map(|v| &v.key);
                let line = self.lines.iter().find(|line| Some(&line.view.key) == key);
                let Some(line) = line else {
                    return Err(format!("slot {k} showed no endpoint that is here"));
                };
                self.detail = Some(line.of[0]);
            }
            PanelIntent::List if !list_shown => self.detail = None,
            PanelIntent::Grant => {
                let offered = seen.detail.as_ref().and_then(|d| d.grant.clone());
                let Some(g) = offered else {
                    return Err("the panel offered no grant".to_owned());
                };
                self.asked = Some(g);
            }
            PanelIntent::Row(_) | PanelIntent::List => {
                return Err("the panel showed the other view".to_owned());
            }
            PanelIntent::Line(k) => {
                let line = seen.detail.as_ref().and_then(|d| d.lines.get(k));
                if line.and_then(|l| l.act) != Some(Act::EngineRecord) {
                    return Err(format!("the line in slot {k} does nothing"));
                }
                self.engine_record = !self.engine_record;
            }
            PanelIntent::Copy(_)
            | PanelIntent::Open
            | PanelIntent::Send
            | PanelIntent::Compose
            | PanelIntent::Choice(..) => {
                return Err("a refusal's detail offers no copy, no send and no proof".to_owned());
            }
            PanelIntent::Sort | PanelIntent::Attacker => {
                return Err("the list has one order".to_owned());
            }
            PanelIntent::Tab(_) | PanelIntent::Filter | PanelIntent::FilterClear => {
                unreachable!(
                    "the panel's tabs and its filter are the session's PanelView's to answer"
                )
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::surface::RefusedWitness;
    use apiclient_zone::splits::Splits;

    fn refused(seq: u64, address: &str, value: &str) -> RefusedRow {
        let url = url::Url::parse(address, None).expect("an address");
        RefusedRow {
            seq,
            method: "POST".to_owned(),
            url: format!("{address}?t={seq}"),
            origin: url.origin().to_string(),
            signal: "method".to_owned(),
            value: value.to_owned(),
            sightings: seq + 1,
            witnesses: vec![RefusedWitness {
                fetch: seq,
                leg: "actual".to_owned(),
                redirect: false,
                destination: "empty".to_owned(),
                requester: None,
                signals: format!("method={value}"),
            }],
        }
    }

    fn grants(_: &str, _: &str, value: &str) -> Grant {
        match value {
            "POST" => Grant::Releases {
                permits: vec![("method", "POST")],
                released: vec![(0, vec![0]), (2, vec![0])],
            },
            _ => Grant::None("no".to_owned()),
        }
    }

    /// An endpoint is one line with each reason, and its detail says what else a grant would send.
    #[test]
    fn an_endpoint_is_one_line() {
        let mut store = RecordStore::with(Splits::default());
        let mut l = EgressList::default();
        let api = RecordList::new(Tab::Api);
        for (seq, address, value) in [
            (0, "https://b.test/api", "POST"),
            (1, "https://b.test/api", "PUT"),
            (2, "https://b.test/other", "POST"),
            (3, "https://a.test/api", "POST"),
        ] {
            store.refused(refused(seq, address, value));
        }
        assert!(l.fold(&store, &api) && !l.fold(&store, &api));
        let shown = l.view(&grants);
        let of = |r: &RowView| (r.main.clone(), r.sub.clone());
        let post = "a POST may change something there";
        let own = format!("not sent: {post}; a PUT may change something there");
        let said = |main: &str, sub: &str| (main.to_owned(), sub.to_owned());
        assert_eq!(
            shown.rows.iter().map(of).collect::<Vec<_>>(),
            [
                said("https://a.test/api", ""),
                said("https://b.test/api", &own),
                said("https://b.test/other", ""),
            ]
        );
        assert!(shown.above.starts_with(&format!("Not sent: {post}. ")));
        l.filter(&Words::of("method=post b.test"));
        assert_eq!((l.count(), l.view(&grants).rows.len()), ((3, 2), 2));
        l.filter(&Words::default());
        assert!(l.act(PanelIntent::Sort, &shown).is_err());
        assert!(l.act(PanelIntent::Grant, &shown).is_err());
        l.act(PanelIntent::Row(1), &shown).unwrap();
        let shown = l.view(&grants);
        let d = shown.detail.as_ref().expect("it is shown");
        let is_told = |line: &&DetailLine| ["this", "also sends", ""].contains(&&line.label[..]);
        let told = d.lines.iter().filter(is_told).map(|line| &line.value[..]);
        assert_eq!(
            told.collect::<Vec<_>>(),
            [
                "sent",
                "POST https://b.test/other",
                "no permission sends it: no"
            ]
        );
        let post = ["https://b.test", "method", "POST"].map(str::to_owned);
        let post: Refusal = post.into();
        assert_eq!(d.grant, Some(post.clone()));
        l.act(PanelIntent::Grant, &shown).unwrap();
        assert_eq!(l.take_asked(), Some(post));
    }
}
