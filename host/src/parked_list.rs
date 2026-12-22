//! The solver panel's Unsolved list as the zone keeps it: every sink an attacker source reached whose search has
//! fired no breakout (solver/solve.h's parked search), folded from the record store's feed as it lands, one row
//! per origin and search in the order the zone first learned it. These are not records: nothing was proven, so
//! they enter no class count and no finding count. They are listed because omitting them would read as "no
//! attacker input reaches a sink", a verdict no search states; the panel's head counts them on every tab.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use apiclient_view::surface::{
    Change, Feed, ParkedRow, RecordClass, Row, RowKey, Search, SenderPin,
};

use crate::panel_document::{self, Detail, PanelIntent, PanelState, RowRef, RowView, Tab};
use crate::record_detail::{self, DetailLine, Lines};
use crate::surface_list::{Paged, page};

type Key = (String, Search);

#[derive(Debug, Default)]
pub struct ParkedList {
    /// The feed revision folded.
    seen: u64,
    learned: u64,
    /// Each search's row and the order the zone first learned it in.
    rows: HashMap<Key, (u64, ParkedRow)>,
    order: BTreeMap<u64, Key>,
    first: usize,
    /// The search whose detail is shown, and its first line in view.
    detail: Option<Key>,
    detail_first: usize,
}

/// `n` `thing`s, in the singular for one.
fn counted(n: u64, thing: &str) -> String {
    format!("{n} {thing}{}", if n == 1 { "" } else { "s" })
}

/// The sums over a row's instances: candidate runs seeded, and breakouts that arrived at the sink.
/// The senders one path needs together, by the origin each must have. An origin compared after a computation is named
/// with what was compared, since the sender's own may be spelled otherwise.
fn senders(together: &[SenderPin]) -> String {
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
        [one] => one.clone(),
        all => format!("{}, all in one visit", all.join(" and ")),
    }
}

fn totals(p: &ParkedRow) -> (u64, u64) {
    p.searches
        .iter()
        .fold((0, 0), |(t, r), s| (t + s.tried, r + s.reached))
}

impl ParkedList {
    /// The feed's changes since the last fold folded in; whether any reached the list.
    pub fn fold(&mut self, feed: &Feed) -> bool {
        if feed.revision() == self.seen {
            return false;
        }
        let mut any = false;
        for change in feed.changes_since(self.seen) {
            match change {
                Change::Upsert(Row::Parked(p)) => {
                    let key = (p.partition.clone(), p.search.clone());
                    let learned = match self.rows.get(&key) {
                        Some((at, _)) => *at,
                        None => {
                            self.learned += 1;
                            self.order.insert(self.learned, key.clone());
                            self.learned
                        }
                    };
                    self.rows.insert(key, (learned, *p));
                    any = true;
                }
                Change::Removed(RowKey::Parked(partition, search)) => {
                    if let Some((at, _)) = self.rows.remove(&(partition, search)) {
                        self.order.remove(&at);
                    }
                    any = true;
                }
                Change::Upsert(_) | Change::Removed(_) => {}
            }
        }
        self.seen = feed.revision();
        if self.first >= self.order.len() {
            self.first = self.order.len().saturating_sub(1);
        }
        any
    }

    /// How many searches stand unsolved.
    pub fn count(&self) -> usize {
        self.order.len()
    }

    fn row(&self, key: &Key) -> RowView {
        let p = &self.rows[key].1;
        let (tried, reached) = totals(p);
        let mut facts = vec![
            format!("source {}", p.search.source),
            format!("{} tried", counted(tried, "run")),
            format!("{} arrived", counted(reached, "breakout")),
        ];
        if p.searches.len() > 1 {
            facts.push(format!("in {} instances", p.searches.len()));
        }
        facts.extend(
            p.searches
                .iter()
                .filter_map(|s| s.no_breakout.as_ref())
                .map(|w| format!("no breakout: {w}")),
        );
        // Each directive once, however many policies and instances it refused a breakout in.
        let blocks = p.searches.iter().flat_map(|s| &s.policy_blocks);
        let directives: BTreeSet<&str> = blocks.map(|b| b.directive.as_str()).collect();
        facts.extend(directives.iter().map(|d| format!("blocked by {d}")));
        if p.searches.iter().any(|s| !s.sender_demand.is_empty()) {
            facts.push("waits on a sender".to_owned());
        }
        facts.push("unsolved".to_owned());
        RowView {
            key: RowRef::Parked(p.partition.clone(), p.search.clone()),
            tag: panel_document::tag(p.class),
            tag_class: "parked",
            origin: p.partition.clone(),
            method: "sink".to_owned(),
            address: p.search.sink.clone(),
            facts: facts.join(" \u{B7} "),
            chosen: false,
        }
    }

    fn detail_lines(p: &ParkedRow) -> Vec<DetailLine> {
        let mut l = Lines::default();
        l.heading("Unsolved search");
        l.field(
            "class",
            match p.class {
                RecordClass::RequestFinding => "a request-class finding, if a breakout fires",
                _ => "a sink finding, if a breakout fires",
            },
        );
        l.field("sink", &p.search.sink);
        l.field("source", &p.search.source);
        l.field("origin", &p.partition);
        l.field(
            "means",
            "an attacker source reaches this sink and no breakout has fired yet; the search states how far it \
             got, never that the sink is safe",
        );
        let n = p.searches.len();
        for (k, s) in p.searches.iter().enumerate() {
            l.heading(&if n == 1 {
                "Search".to_owned()
            } else {
                format!("Search {} of {n}", k + 1)
            });
            l.field("tried", &counted(s.tried, "candidate run"));
            l.field(
                "reached",
                &format!("{} arrived at the sink", counted(s.reached, "breakout")),
            );
            l.opt("no breakout", &s.no_breakout);
            for (k, together) in s.sender_demand.iter().enumerate() {
                let label = if k == 0 {
                    "waits for a message from"
                } else {
                    "or from"
                };
                l.field(label, &senders(together));
            }
            for b in &s.policy_blocks {
                l.heading("Blocked by the page's policy");
                l.field("directive", &b.directive);
                l.field("policy", &b.policy);
                l.field("payload", &b.poc);
                l.field(
                    "means",
                    "the payload reached the sink and this directive refused to run it",
                );
            }
            record_detail::delivery(&mut l, &s.delivery);
        }
        l.0
    }

    /// The panel's state with `slots` row slots.
    pub fn view(&self, slots: usize) -> PanelState {
        let rows: Vec<RowView> = self
            .order
            .values()
            .skip(self.first)
            .take(slots)
            .map(|k| self.row(k))
            .collect();
        let n = panel_document::lines(slots);
        let detail = self.detail.as_ref().map(|key| {
            let row = self.rows.get(key).map(|(_, p)| p);
            let lines = row.map(Self::detail_lines).unwrap_or_default();
            let first = self.detail_first.min(lines.len().saturating_sub(1));
            Detail {
                title: format!("sink {} from {}", key.1.sink, key.1.source),
                total: lines.len(),
                lines: lines.into_iter().skip(first).take(n).collect(),
                first,
                gone: row.is_none(),
                grant: None,
                copies: Vec::new(),
                send: None,
                form: false,
                open: false,
                said: String::new(),
            }
        });
        PanelState {
            tab: Tab::Parked,
            refused: 0,
            gaps: 0,
            parked: self.count(),
            classes: [(true, 0); 4],
            facts: [false; 5],
            sort: panel_document::Sort::Learned,
            descending: false,
            rows,
            selected: None,
            first: self.first,
            total: self.order.len(),
            detail,
            picker: false,
            chosen: vec![],
        }
    }

    /// The person's `intent` on the Unsolved list that showed `seen` in `slots` slots, validated against it.
    pub fn act(
        &mut self,
        intent: PanelIntent,
        seen: &PanelState,
        slots: usize,
    ) -> Result<(), String> {
        let list_shown = seen.detail.is_none();
        match intent {
            PanelIntent::Row(k) if list_shown => {
                let Some(RowRef::Parked(partition, search)) = seen.rows.get(k).map(|v| &v.key)
                else {
                    return Err(format!("slot {k} showed no search"));
                };
                self.detail = Some((partition.clone(), search.clone()));
                self.detail_first = 0;
            }
            PanelIntent::List if !list_shown => self.detail = None,
            PanelIntent::PageUp | PanelIntent::PageDown => {
                match page(intent, seen, slots, self.order.len())? {
                    Paged::List(first) => self.first = first,
                    Paged::Detail(first) => self.detail_first = first,
                }
            }
            PanelIntent::Row(_) | PanelIntent::List => {
                return Err("the panel showed the other view".to_owned());
            }
            PanelIntent::Grant
            | PanelIntent::Copy(_)
            | PanelIntent::Open
            | PanelIntent::Send
            | PanelIntent::Line(_) => {
                return Err("a search's detail offers no such act".to_owned());
            }
            PanelIntent::Class(_)
            | PanelIntent::Fact(_)
            | PanelIntent::Sort(_)
            | PanelIntent::Where
            | PanelIntent::WhereClear => {
                return Err("the Unsolved list shows no filters".to_owned());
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
    use apiclient_view::surface::{FindingDelivery, ParkedSearch, PolicyBlock};

    fn parked(partition: &str, sink: &str, searches: &[(u64, u64)]) -> Row {
        Row::Parked(Box::new(ParkedRow {
            partition: partition.to_owned(),
            search: Search {
                sink: sink.to_owned(),
                source: "location.hash".to_owned(),
            },
            class: if sink == "request" {
                RecordClass::RequestFinding
            } else {
                RecordClass::SinkFinding
            },
            searches: searches
                .iter()
                .map(|&(tried, reached)| ParkedSearch {
                    tried,
                    reached,
                    no_breakout: None,
                    sender_demand: vec![],
                    policy_blocks: vec![],
                    delivery: FindingDelivery {
                        kind: Some("url-fragment".to_owned()),
                        ..FindingDelivery::default()
                    },
                })
                .collect(),
        }))
    }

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
        assert_eq!(senders(std::slice::from_ref(&a)), "https://a.example");
        assert_eq!(
            senders(&[a, pin("b.example", Some("message origin.host"))]),
            "https://a.example and a sender whose message origin.host is b.example, all in one visit"
        );
    }

    /// Searches list in the order the zone first learned them, each with its instances' sums and the class a
    /// fire would file; a restated search keeps its place and one that left the store leaves the list.
    #[test]
    fn searches_fold_in_learned_order() {
        let (mut feed, mut l) = (Feed::default(), ParkedList::default());
        feed.upsert(parked("https://a.test", "innerHTML", &[(3, 0)]));
        feed.upsert(parked("https://a.test", "request", &[(1, 1)]));
        assert!(l.fold(&feed));
        assert!(!l.fold(&feed), "an unchanged feed is no change");
        feed.upsert(parked("https://a.test", "innerHTML", &[(4, 0), (2, 1)]));
        l.fold(&feed);
        let shown = l.view(5);
        let rows: Vec<(&str, &str, &str)> = shown
            .rows
            .iter()
            .map(|r| (r.tag, r.address.as_str(), r.facts.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "SINK",
                    "innerHTML",
                    "source location.hash \u{B7} 6 runs tried \u{B7} 1 breakout arrived \u{B7} in 2 \
                     instances \u{B7} unsolved"
                ),
                (
                    "REQ",
                    "request",
                    "source location.hash \u{B7} 1 run tried \u{B7} 1 breakout arrived \u{B7} unsolved"
                ),
            ]
        );
        assert_eq!((l.count(), shown.parked, shown.tab), (2, 2, Tab::Parked));
        feed.remove(&parked("https://a.test", "innerHTML", &[]).key());
        l.fold(&feed);
        let rows: Vec<String> = l.view(5).rows.into_iter().map(|r| r.address).collect();
        assert_eq!(rows, ["request"]);
    }

    /// A slot opens its search's detail, which states each instance's search and its delivery; the list's
    /// filters are refused, the detail says when its search left the store, and it goes back to the list.
    #[test]
    fn a_searchs_detail() {
        let (mut feed, mut l) = (Feed::default(), ParkedList::default());
        feed.upsert(parked("https://a.test", "innerHTML", &[(3, 0), (2, 1)]));
        l.fold(&feed);
        let shown = l.view(3);
        assert!(l.act(PanelIntent::Where, &shown, 3).is_err());
        assert!(
            l.act(PanelIntent::Row(1), &shown, 3).is_err(),
            "slot 1 showed nothing"
        );
        l.act(PanelIntent::Row(0), &shown, 3).unwrap();
        let d = l.view(60).detail.expect("the detail is shown");
        assert_eq!(d.title, "sink innerHTML from location.hash");
        let tried: Vec<&str> = d
            .lines
            .iter()
            .filter(|x| x.label == "tried" || x.label == "kind")
            .map(|x| x.value.as_str())
            .collect();
        assert_eq!(
            tried,
            [
                "3 candidate runs",
                "url-fragment",
                "2 candidate runs",
                "url-fragment"
            ]
        );
        assert!(
            d.lines
                .iter()
                .any(|x| x.heading && x.label == "Search 2 of 2")
        );
        feed.remove(&parked("https://a.test", "innerHTML", &[]).key());
        l.fold(&feed);
        let shown = l.view(3);
        assert!(shown.detail.as_ref().is_some_and(|d| d.gone));
        l.act(PanelIntent::List, &shown, 3).unwrap();
        assert_eq!(l.view(3).detail, None);
    }

    /// A search a policy refused names the directive once in its row, and each refusal in its detail.
    #[test]
    fn a_refused_search_names_the_directive() {
        let Row::Parked(mut p) = parked("https://a.test", "location", &[(3, 1), (2, 1)]) else {
            unreachable!("parked builds a parked row")
        };
        for s in &mut p.searches {
            s.policy_blocks = vec![PolicyBlock {
                directive: "script-src-elem".to_owned(),
                policy: "script-src 'self'".to_owned(),
                poc: "javascript:x".to_owned(),
            }];
        }
        let mut feed = Feed::default();
        feed.upsert(Row::Parked(p));
        let mut l = ParkedList::default();
        l.fold(&feed);
        let shown = l.view(4);
        let facts = &shown.rows[0].facts;
        assert_eq!(facts.matches("blocked by script-src-elem").count(), 1);
        let detail = ParkedList::detail_lines(&l.rows.values().next().expect("a row").1);
        let policies = detail.iter().filter(|d| d.value == "script-src 'self'");
        assert_eq!(policies.count(), 2);
    }
}
