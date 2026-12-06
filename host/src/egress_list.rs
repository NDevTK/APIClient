//! The solver panel's Egress list as the zone keeps it: the requests the egress decision refused to send,
//! folded from the record store's feed as they land and grouped by the origin they reach and the signal value
//! that refused them, since a grant names one origin and one signal value. A group's detail lists every recorded
//! request in it. Refused requests are recorded requests, never the observed world's passive traffic.

use std::collections::BTreeMap;

use apiclient_view::surface::{Change, Feed, RefusedRow, Row, RowKey};

use crate::panel_document::{self, Detail, PanelIntent, PanelState, RowRef, RowView, Tab};
use crate::record_detail::{DetailLine, Lines};
use crate::surface_list::{Paged, page};

/// A group: the origin, the refusing signal and its value.
type Group = (String, String, String);

#[derive(Debug, Default)]
pub struct EgressList {
    /// The feed revision folded.
    seen: u64,
    /// Each group's refused requests by the zone's order.
    groups: BTreeMap<Group, BTreeMap<u64, RefusedRow>>,
    count: usize,
    first: usize,
    /// The group whose detail is shown, and its first line in view.
    detail: Option<Group>,
    detail_first: usize,
}

fn group_of(r: &RefusedRow) -> Group {
    (r.origin.clone(), r.signal.clone(), r.value.clone())
}

impl EgressList {
    /// The feed's changes since the last fold folded in; whether any reached the list.
    pub fn fold(&mut self, feed: &Feed) -> bool {
        if feed.revision() == self.seen {
            return false;
        }
        let mut any = false;
        for change in feed.changes_since(self.seen) {
            match change {
                Change::Upsert(Row::Refused(r)) => {
                    let g = self.groups.entry(group_of(&r)).or_default();
                    if g.insert(r.seq, *r).is_none() {
                        self.count += 1;
                    }
                    any = true;
                }
                Change::Removed(RowKey::Refused(seq)) => {
                    for g in self.groups.values_mut() {
                        if g.remove(&seq).is_some() {
                            self.count -= 1;
                        }
                    }
                    self.groups.retain(|_, g| !g.is_empty());
                    any = true;
                }
                Change::Upsert(_) | Change::Removed(_) => {}
            }
        }
        self.seen = feed.revision();
        if self.first >= self.groups.len() {
            self.first = self.groups.len().saturating_sub(1);
        }
        any
    }

    /// How many refused requests the list holds.
    pub fn count(&self) -> usize {
        self.count
    }

    fn detail_lines(&self, g: &Group) -> Vec<DetailLine> {
        let mut l = Lines::default();
        l.heading("Refused, not sent");
        l.field("origin", &g.0);
        l.field("refused by", &format!("{}={}", g.1, g.2));
        let rows = self.groups.get(g).map_or(0, BTreeMap::len);
        l.field("requests", &rows.to_string());
        for r in self.groups.get(g).into_iter().flat_map(BTreeMap::values) {
            l.heading(&format!("{} {}", r.method, r.leg));
            l.field("url", &r.url);
            l.field("destination", &r.destination);
            if let Some((url, origin)) = &r.requester {
                l.field("requester", &format!("{url} ({origin})"));
            }
            if r.redirect {
                l.field("hop", "a redirect's");
            }
        }
        l.0
    }

    /// The panel's state with `slots` row slots.
    pub fn view(&self, slots: usize) -> PanelState {
        let rows: Vec<RowView> = self
            .groups
            .iter()
            .skip(self.first)
            .take(slots)
            .map(|(g, reqs)| {
                let last = reqs.values().next_back().expect("a group holds a request");
                RowView {
                    key: RowRef::Refusal {
                        origin: g.0.clone(),
                        signal: g.1.clone(),
                        value: g.2.clone(),
                    },
                    tag: "HELD",
                    tag_class: "refused",
                    origin: g.0.clone(),
                    method: last.method.clone(),
                    address: last.url.clone(),
                    facts: format!("refused by {}={} \u{B7} {} requests", g.1, g.2, reqs.len()),
                }
            })
            .collect();
        let n = panel_document::lines(slots);
        let detail = self.detail.as_ref().map(|g| {
            let lines = self.detail_lines(g);
            let first = self.detail_first.min(lines.len().saturating_sub(1));
            Detail {
                title: format!("{} refused by {}={}", g.0, g.1, g.2),
                total: lines.len(),
                lines: lines.into_iter().skip(first).take(n).collect(),
                first,
                gone: !self.groups.contains_key(g),
            }
        });
        PanelState {
            tab: Tab::Egress,
            refused: self.count,
            classes: [(true, 0); 4],
            facts: [false; 5],
            sort: panel_document::Sort::Learned,
            descending: false,
            rows,
            selected: None,
            first: self.first,
            total: self.groups.len(),
            detail,
        }
    }

    /// The person's `intent` on the Egress list that showed `seen` in `slots` slots, validated against it.
    pub fn act(
        &mut self,
        intent: PanelIntent,
        seen: &PanelState,
        slots: usize,
    ) -> Result<(), String> {
        let list_shown = seen.detail.is_none();
        match intent {
            PanelIntent::Row(k) if list_shown => {
                let Some(RowRef::Refusal {
                    origin,
                    signal,
                    value,
                }) = seen.rows.get(k).map(|v| &v.key)
                else {
                    return Err(format!("slot {k} showed no refusal group"));
                };
                self.detail = Some((origin.clone(), signal.clone(), value.clone()));
                self.detail_first = 0;
            }
            PanelIntent::List if !list_shown => self.detail = None,
            PanelIntent::PageUp | PanelIntent::PageDown => {
                match page(intent, seen, slots, self.groups.len())? {
                    Paged::List(first) => self.first = first,
                    Paged::Detail(first) => self.detail_first = first,
                }
            }
            PanelIntent::Row(_) | PanelIntent::List => {
                return Err("the panel showed the other view".to_owned());
            }
            PanelIntent::Class(_) | PanelIntent::Fact(_) | PanelIntent::Sort(_) => {
                return Err("the Egress list shows no filters".to_owned());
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

    fn refused(seq: u64, origin: &str, value: &str) -> Row {
        Row::Refused(Box::new(RefusedRow {
            seq,
            fetch: seq,
            leg: "actual".to_owned(),
            method: "POST".to_owned(),
            url: format!("{origin}/api/{seq}"),
            origin: origin.to_owned(),
            destination: "empty".to_owned(),
            requester: None,
            signal: "method".to_owned(),
            value: value.to_owned(),
            redirect: false,
        }))
    }

    /// Refusals group by origin and the refusing signal value; a group's detail lists each request, and a
    /// removed refusal leaves its group and the count.
    #[test]
    fn refusals_group_by_origin_and_signal() {
        let (mut feed, mut l) = (Feed::default(), EgressList::default());
        feed.upsert(refused(0, "https://b.test", "POST"));
        feed.upsert(refused(1, "https://a.test", "POST"));
        feed.upsert(refused(2, "https://b.test", "POST"));
        feed.upsert(refused(3, "https://b.test", "PUT"));
        assert!(l.fold(&feed));
        let shown = l.view(5);
        let origins: Vec<(&str, &str)> = shown
            .rows
            .iter()
            .map(|r| (r.origin.as_str(), r.facts.as_str()))
            .collect();
        assert_eq!(
            origins,
            [
                ("https://a.test", "refused by method=POST \u{B7} 1 requests"),
                ("https://b.test", "refused by method=POST \u{B7} 2 requests"),
                ("https://b.test", "refused by method=PUT \u{B7} 1 requests"),
            ]
        );
        assert_eq!((l.count(), shown.total), (4, 3));
        assert!(
            l.act(PanelIntent::Sort(panel_document::Sort::Method), &shown, 5)
                .is_err()
        );
        l.act(PanelIntent::Row(1), &shown, 5).unwrap();
        let d = l.view(5).detail.unwrap();
        let urls: Vec<&str> = d
            .lines
            .iter()
            .filter(|x| x.label == "url")
            .map(|x| x.value.as_str())
            .collect();
        assert_eq!(urls, ["https://b.test/api/0", "https://b.test/api/2"]);
        feed.remove(&refused(1, "https://a.test", "POST").key());
        l.fold(&feed);
        assert_eq!((l.count(), l.view(5).total), (3, 2));
    }
}
