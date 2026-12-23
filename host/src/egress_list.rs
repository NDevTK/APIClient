//! The solver panel's Not sent list as the zone keeps it: the requests the egress decision refused to send, one
//! per identity, folded from the record store's feed as they land and grouped by the origin they reach and the
//! signal value that refused them. A group's detail lists every refused request in it with its sightings and
//! witnesses, and the grant at its origin that releases them, as the policy itself computes it on a copy with
//! the grant added (fetch.rs's ZoneFetch::grant), with a control that asks the zone to confirm that grant.
//! Refused requests are recorded requests, never the observed world's passive traffic.

use std::collections::{BTreeMap, BTreeSet};

use apiclient_view::surface::{Change, Feed, RefusedRow, Row, RowKey};

use crate::fetch::Grant;
use crate::panel_document::{
    self, Count, Detail, PanelIntent, PanelState, Room, RowRef, RowTone, RowView, Tab,
};
use crate::person_send::stripped;
use crate::plain_words;
use crate::record_detail::{Act, DetailLine, Lines};
use crate::record_list::Paged;
use crate::record_row::counted;
use crate::text_filter::Words;

/// The policy's grant that releases what a signal value refused at an origin.
pub type Grants<'a> = &'a dyn Fn(&str, &str, &str) -> Grant;

/// A group: the origin, the refusing signal and its value.
pub type Group = (String, String, String);

#[derive(Debug, Default)]
pub struct EgressList {
    /// The feed revision folded.
    seen: u64,
    /// Each group's refused requests by the zone's order.
    groups: BTreeMap<Group, BTreeMap<u64, RefusedRow>>,
    /// How many refused requests the groups hold.
    count: usize,
    words: Words,
    first: usize,
    /// The group whose detail is shown, and its first line in view.
    detail: Option<Group>,
    detail_first: usize,
    /// Whether the person has a detail's engine record opened.
    engine_record: bool,
    /// The group whose grant the person asked the zone to confirm, until the session takes it.
    asked: Option<Group>,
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
        self.first = self.first.min(self.passing().count().saturating_sub(1));
        any
    }

    pub fn filter(&mut self, words: &Words) {
        if self.words != *words {
            self.words = words.clone();
            self.first = 0;
        }
    }

    /// How many refused requests the list holds, and how many of them stand in a group the filter passes.
    pub fn count(&self) -> Count {
        (self.count, self.passing().map(|(_, r)| r.len()).sum())
    }

    /// The groups the filter passes: those with a request that holds its words, or whose signal does.
    fn passing(&self) -> impl Iterator<Item = (&Group, &BTreeMap<u64, RefusedRow>)> {
        self.groups.iter().filter(|(g, rows)| {
            self.words.is_empty()
                || rows.values().any(|r| {
                    let text = format!("{} {} {}={}", r.method, r.url, g.1, g.2);
                    self.words.pass(&text.to_lowercase())
                })
        })
    }

    /// The group whose grant the person asked to confirm, taken.
    pub fn take_asked(&mut self) -> Option<Group> {
        self.asked.take()
    }

    fn detail_lines(&self, g: &Group, grant: &Grant, columns: usize) -> Vec<DetailLine> {
        let mut l = Lines::new(columns);
        let rows = self.groups.get(g).into_iter().flat_map(BTreeMap::values);
        let freed: BTreeMap<u64, &[usize]> = match grant {
            Grant::None(_) => BTreeMap::new(),
            Grant::Releases { released, .. } => {
                released.iter().map(|(seq, ws)| (*seq, &ws[..])).collect()
            }
        };
        l.heading("Not sent");
        l.field("why", &plain_words::refusal(&g.1, &g.2));
        for r in rows.clone() {
            l.heading(&r.method);
            l.field("address", &r.url);
            l.field("wanted", &counted(r.sightings, "time"));
            // The pages that asked, each once.
            let pages = r.witnesses.iter().filter_map(|w| w.requester.as_ref());
            let pages: BTreeSet<&str> = pages.map(|(url, _)| stripped(url)).collect();
            for page in pages {
                l.field("by", page);
            }
            if matches!(grant, Grant::Releases { .. }) {
                let ways = r.witnesses.len();
                let leave = freed.get(&r.seq).map_or(0, |ws| ws.len());
                let after = match leave {
                    0 => "still not sent, for another reason".to_owned(),
                    n if n == ways => "sent".to_owned(),
                    n => format!("sent {n} of the {ways} ways it was asked"),
                };
                l.field("if allowed", &after);
            }
        }
        l.heading("If you allow it");
        l.field("where", &g.0);
        match grant {
            Grant::None(why) => l.field("", &format!("no permission sends these: {why}")),
            Grant::Releases { released, .. } => {
                let here = rows.clone().filter(|r| freed.contains_key(&r.seq)).count();
                l.field(
                    "sends",
                    &format!(
                        "{here} of these {}, {} at this site",
                        rows.clone().count(),
                        released.len()
                    ),
                );
                l.field(
                    "and later",
                    "requests of the same kind there, not every request",
                );
            }
        }
        l.engine_record();
        l.field("refused by", &format!("{}={}", g.1, g.2));
        if let Grant::Releases { permits, .. } = grant {
            let words: Vec<String> = permits.iter().map(|(s, v)| format!("{s}={v}")).collect();
            l.field("permits", &words.join(" "));
        }
        for r in rows {
            for (i, w) in r.witnesses.iter().enumerate() {
                l.heading(&format!("{} {}, way {}", r.method, r.url, i + 1));
                l.field("signals", &w.signals);
                let hop = if w.redirect { ", a redirect's hop" } else { "" };
                l.field("asked as", &format!("{} {}{hop}", w.destination, w.leg));
                if let Some((url, origin)) = &w.requester {
                    l.field("first by", &format!("{url} ({origin})"));
                }
                if matches!(grant, Grant::Releases { .. }) {
                    let leaves = freed.get(&r.seq).is_some_and(|ws| ws.contains(&i));
                    l.field(
                        "after a grant",
                        if leaves {
                            "leaves"
                        } else {
                            "still refused: another signal"
                        },
                    );
                }
            }
        }
        l.folded(self.engine_record)
    }

    /// The panel's state with `slots` row slots, a group's detail stating the grant `grants` answers for it.
    pub fn view(&self, room: Room, grants: Grants<'_>) -> PanelState {
        let rows: Vec<RowView> = self
            .passing()
            .skip(self.first)
            .take(room.slots)
            .map(|(g, reqs)| {
                let last = reqs.values().next_back().expect("a group holds a request");
                RowView {
                    key: RowRef::Refusal {
                        origin: g.0.clone(),
                        signal: g.1.clone(),
                        value: g.2.clone(),
                    },
                    lead: last.method.clone(),
                    main: last.url.clone(),
                    sub: format!(
                        "{} not sent: {}",
                        counted(reqs.len() as u64, "request"),
                        plain_words::refusal(&g.1, &g.2)
                    ),
                    tone: RowTone::Plain,
                }
            })
            .collect();
        let n = panel_document::lines(room.slots);
        let detail = self.detail.as_ref().map(|g| {
            let grant = grants(&g.0, &g.1, &g.2);
            let lines = self.detail_lines(g, &grant, room.columns);
            let first = self.detail_first.min(lines.len().saturating_sub(1));
            Detail {
                title: format!("Not sent: {}", plain_words::refusal(&g.1, &g.2)),
                total: lines.len(),
                lines: lines.into_iter().skip(first).take(n).collect(),
                first,
                gone: !self.groups.contains_key(g),
                grant: matches!(grant, Grant::Releases { .. }).then(|| RowRef::Refusal {
                    origin: g.0.clone(),
                    signal: g.1.clone(),
                    value: g.2.clone(),
                }),
                copies: Vec::new(),
                send: None,
                form: false,
                open: false,
                said: String::new(),
            }
        });
        PanelState {
            first: self.first,
            total: self.passing().count(),
            detail,
            ..PanelState::of(Tab::NotSent, rows)
        }
    }

    /// The view moved to start where `to` says.
    pub fn show_from(&mut self, to: Paged) {
        match to {
            Paged::List(first) => self.first = first.min(self.passing().count().saturating_sub(1)),
            Paged::Detail(first) => self.detail_first = first,
        }
    }

    /// The person's `intent` on the Not sent list that showed `seen`, validated against it.
    pub fn act(&mut self, intent: PanelIntent, seen: &PanelState) -> Result<(), String> {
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
            PanelIntent::Grant => {
                let offered = seen.detail.as_ref().and_then(|d| d.grant.as_ref());
                let Some(RowRef::Refusal {
                    origin,
                    signal,
                    value,
                }) = offered
                else {
                    return Err("the panel offered no grant".to_owned());
                };
                let g = (origin.clone(), signal.clone(), value.clone());
                if self.detail.as_ref() != Some(&g) {
                    return Err("the panel offered the grant of another group".to_owned());
                }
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
            PanelIntent::Copy(_) | PanelIntent::Open | PanelIntent::Send => {
                return Err("a refusal's detail offers no copy, no send and no proof".to_owned());
            }
            PanelIntent::Sort | PanelIntent::Attacker => {
                return Err("the list has one order".to_owned());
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
    use apiclient_view::surface::RefusedWitness;

    fn refused(seq: u64, origin: &str, value: &str) -> Row {
        Row::Refused(Box::new(RefusedRow {
            seq,
            method: "POST".to_owned(),
            url: format!("{origin}/api/{seq}"),
            origin: origin.to_owned(),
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
        }))
    }

    fn grants(_: &str, _: &str, _: &str) -> Grant {
        Grant::Releases {
            permits: vec![("method", "GET")],
            released: vec![(0, vec![0])],
        }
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
        let shown = l.view(room(5), &grants);
        let origins: Vec<(&str, &str)> = shown
            .rows
            .iter()
            .map(|r| (r.main.as_str(), r.sub.as_str()))
            .collect();
        assert_eq!(
            origins,
            [
                (
                    "https://a.test/api/1",
                    "1 request not sent: a POST may change something there"
                ),
                (
                    "https://b.test/api/2",
                    "2 requests not sent: a POST may change something there"
                ),
                (
                    "https://b.test/api/3",
                    "1 request not sent: a PUT may change something there"
                ),
            ]
        );
        assert_eq!((l.count(), shown.total), ((4, 4), 3));
        l.filter(&Words::of("method=post b.test"));
        assert_eq!((l.count(), l.view(room(5), &grants).total), ((4, 2), 1));
        l.filter(&Words::default());
        assert!(l.act(PanelIntent::Sort, &shown).is_err());
        let state_before = shown.clone();
        l.act(PanelIntent::Row(1), &shown).unwrap();
        l.engine_record = true;
        let d = l.view(room(40), &grants).detail.unwrap();
        let grant: Vec<(&str, &str)> = d
            .lines
            .iter()
            .filter(|x| x.label == "sends" || x.label == "after a grant")
            .map(|x| (x.label.as_str(), x.value.as_str()))
            .collect();
        assert_eq!(
            grant,
            [
                ("sends", "1 of these 2, 1 at this site"),
                ("after a grant", "leaves"),
                ("after a grant", "still refused: another signal"),
            ]
        );
        let urls: Vec<&str> = d
            .lines
            .iter()
            .filter(|x| x.label == "address")
            .map(|x| x.value.as_str())
            .collect();
        assert_eq!(urls, ["https://b.test/api/0", "https://b.test/api/2"]);
        // The detail offers its group's grant, which an intent asks for only as shown.
        let shown = l.view(room(40), &grants);
        assert_eq!(
            shown.detail.as_ref().and_then(|d| d.grant.clone()),
            Some(RowRef::Refusal {
                origin: "https://b.test".to_owned(),
                signal: "method".to_owned(),
                value: "POST".to_owned(),
            })
        );
        assert!(l.act(PanelIntent::Grant, &state_before).is_err());
        assert_eq!(l.take_asked(), None);
        l.act(PanelIntent::Grant, &shown).unwrap();
        assert_eq!(
            l.take_asked(),
            Some((
                "https://b.test".to_owned(),
                "method".to_owned(),
                "POST".to_owned()
            ))
        );
        let none = l.view(room(40), &|_, _, _| Grant::None("no".to_owned()));
        assert!(l.act(PanelIntent::Grant, &none).is_err());
        // A restated request (a new sighting) replaces its row and adds no request.
        let Row::Refused(mut again) = refused(2, "https://b.test", "POST") else {
            unreachable!()
        };
        again.sightings += 1;
        feed.upsert(Row::Refused(again));
        assert!(l.fold(&feed));
        assert_eq!(l.count().0, 4);
        feed.remove(&refused(1, "https://a.test", "POST").key());
        l.fold(&feed);
        assert_eq!((l.count().0, l.view(room(5), &grants).total), (3, 2));
    }
}
