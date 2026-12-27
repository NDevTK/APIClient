//! The solver panel's Gaps list as the zone keeps it: what pages came to that is not built, folded from the record store's feed as
//! it lands, one row for each with the origins of those pages. The panel's head counts them on every tab, so what was found on a page
//! that came to one is never read as complete. What a visit comes to stands first, and each kind in the order the zone first learned
//! them, so the first can be told apart from the ones that may be its consequences.

use std::collections::{BTreeMap, HashMap};

use apiclient_view::surface::{Change, Construct, Feed, GapRow, Row, RowKey};

use crate::panel_state::{
    Count, Detail, PanelIntent, PanelState, Room, RowRef, RowTone, RowView, Tab,
};
use crate::record_detail::{DetailLine, Lines};
use crate::record_list::Paged;
use crate::record_row::counted;
use crate::text_filter::Words;

/// One construct: the order the zone first learned it in, and its row in each partition that crossed it.
#[derive(Debug)]
struct Crossed {
    learned: u64,
    rows: BTreeMap<String, GapRow>,
}

#[derive(Debug, Default)]
pub struct GapList {
    /// The feed revision folded.
    seen: u64,
    learned: u64,
    constructs: HashMap<Construct, Crossed>,
    /// The constructs in the order the zone first learned them.
    order: BTreeMap<u64, Construct>,
    words: Words,
    first: usize,
    /// The construct whose detail is shown, and its first line in view.
    detail: Option<Construct>,
    detail_first: usize,
}

impl GapList {
    /// The feed's changes since the last fold folded in; whether any reached the list.
    pub fn fold(&mut self, feed: &Feed) -> bool {
        if feed.revision() == self.seen {
            return false;
        }
        let mut any = false;
        for change in feed.changes_since(self.seen) {
            match change {
                Change::Upsert(Row::Gap(g)) => {
                    let c = match self.constructs.get_mut(&g.construct) {
                        Some(c) => c,
                        None => {
                            self.learned += 1;
                            self.order.insert(self.learned, g.construct.clone());
                            self.constructs
                                .entry(g.construct.clone())
                                .or_insert(Crossed {
                                    learned: self.learned,
                                    rows: BTreeMap::new(),
                                })
                        }
                    };
                    c.rows.insert(g.partition.clone(), g);
                    any = true;
                }
                Change::Removed(RowKey::Gap(partition, construct)) => {
                    if let Some(c) = self.constructs.get_mut(&construct) {
                        c.rows.remove(&partition);
                        if c.rows.is_empty() {
                            let learned = c.learned;
                            self.constructs.remove(&construct);
                            self.order.remove(&learned);
                        }
                    }
                    any = true;
                }
                Change::Upsert(_) | Change::Removed(_) => {}
            }
        }
        self.seen = feed.revision();
        self.first = self.first.min(self.count().1.saturating_sub(1));
        any
    }

    pub fn filter(&mut self, words: &Words) {
        if self.words != *words {
            self.words = words.clone();
            self.first = 0;
        }
    }

    /// How many distinct constructs runs crossed, and how many of them the filter passes.
    pub fn count(&self) -> Count {
        (self.order.len(), self.passing().count())
    }

    /// The constructs the filter passes, in order.
    fn passing(&self) -> impl Iterator<Item = &Construct> {
        let of = |on_visit| {
            let all = self.order.values();
            all.filter(move |c| self.is_on_visit(c) == on_visit)
        };
        of(true)
            .chain(of(false))
            .filter(|c| self.words.pass(&c.message.to_lowercase()))
    }

    fn is_on_visit(&self, c: &Construct) -> bool {
        self.constructs[c].rows.values().any(|r| r.on_visit)
    }

    fn detail_lines(&self, c: &Construct, columns: usize) -> Vec<DetailLine> {
        let mut l = Lines::new(columns);
        l.heading("Not built");
        l.field("what", &c.message);
        l.field(
            "means",
            "a page came to this, which the browser does not have yet, so what lay behind it on that path was not seen",
        );
        let rows = self.constructs.get(c).map(|x| &x.rows);
        for r in rows.into_iter().flat_map(BTreeMap::values) {
            l.field("origin", &r.partition);
            l.field("pages", &r.reached.to_string());
            let path = match r.on_visit {
                true => "the one that a visit takes",
                false => "not the one that a visit takes",
            };
            l.field("path", path);
        }
        l.0
    }

    fn row(&self, c: &Construct) -> RowView {
        let rows = &self.constructs[c].rows;
        let first = rows.values().next().expect("a construct holds a row");
        let pages: u64 = rows.values().map(|r| r.reached).sum();
        let at = match rows.len() {
            1 => first.partition.clone(),
            n => format!("{n} origins"),
        };
        let pages = counted(pages, "page");
        let on = if self.is_on_visit(c) {
            ", on the visit"
        } else {
            ""
        };
        RowView {
            key: RowRef::Gap(c.clone()),
            lead: String::new(),
            main: c.message.clone(),
            sub: format!("{pages} of {at}{on}"),
            tone: RowTone::Plain,
        }
    }

    /// The panel's state with `slots` row slots.
    pub fn view(&self, room: Room) -> PanelState {
        let rows: Vec<RowView> = self
            .passing()
            .skip(self.first)
            .take(room.slots)
            .map(|c| self.row(c))
            .collect();
        let n = room.lines();
        let detail = self.detail.as_ref().map(|c| {
            let lines = self.detail_lines(c, room.columns);
            let first = self.detail_first.min(lines.len().saturating_sub(1));
            Detail {
                title: c.message.clone(),
                total: lines.len(),
                lines: lines.into_iter().skip(first).take(n).collect(),
                first,
                gone: !self.constructs.contains_key(c),
                grant: None,
                copies: Vec::new(),
                send: None,
                form: false,
                open: false,
                said: String::new(),
            }
        });
        PanelState {
            first: self.first,
            total: self.count().1,
            detail,
            ..PanelState::of(Tab::Gaps, rows)
        }
    }

    /// The view moved to start where `to` says.
    pub fn show_from(&mut self, to: Paged) {
        match to {
            Paged::List(first) => self.first = first.min(self.count().1.saturating_sub(1)),
            Paged::Detail(first) => self.detail_first = first,
        }
    }

    /// The person's `intent` on the Gaps list that showed `seen`, validated against it.
    pub fn act(&mut self, intent: PanelIntent, seen: &PanelState) -> Result<(), String> {
        let list_shown = seen.detail.is_none();
        match intent {
            PanelIntent::Row(k) if list_shown => {
                let Some(RowRef::Gap(c)) = seen.rows.get(k).map(|v| &v.key) else {
                    return Err(format!("slot {k} showed no gap"));
                };
                self.detail = Some(c.clone());
                self.detail_first = 0;
            }
            PanelIntent::List if !list_shown => self.detail = None,
            PanelIntent::Row(_) | PanelIntent::List => {
                return Err("the panel showed the other view".to_owned());
            }
            PanelIntent::Grant
            | PanelIntent::Copy(_)
            | PanelIntent::Open
            | PanelIntent::Send
            | PanelIntent::Line(_) => {
                return Err("a gap's detail offers no such act".to_owned());
            }
            PanelIntent::Sort | PanelIntent::Attacker => {
                return Err("the Gaps list has one order".to_owned());
            }
            PanelIntent::Tab(_)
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
    use crate::panel_state::room;

    fn gap(partition: &str, message: &str, reached: u64) -> Row {
        Row::Gap(GapRow {
            partition: partition.to_owned(),
            construct: Construct {
                message: message.to_owned(),
            },
            reached,
            on_visit: message == "unbuilt v",
        })
    }

    /// Constructs list in the order the zone first learned them, a construct crossed in two origins once with
    /// both; a restated count replaces its row, and a construct leaves with its last row.
    #[test]
    fn constructs_fold_in_learned_order() {
        let (mut feed, mut l) = (Feed::default(), GapList::default());
        feed.upsert(gap("https://b.test", "unbuilt z", 1));
        feed.upsert(gap("https://a.test", "unbuilt a", 2));
        feed.upsert(gap("https://a.test", "unbuilt z", 3));
        feed.upsert(gap("https://a.test", "unbuilt v", 1));
        assert!(l.fold(&feed));
        assert!(!l.fold(&feed), "an unchanged feed is no change");
        let shown = l.view(room(5));
        let rows: Vec<(&str, &str)> = shown
            .rows
            .iter()
            .map(|r| (r.main.as_str(), r.sub.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("unbuilt v", "1 page of https://a.test, on the visit"),
                ("unbuilt z", "4 pages of 2 origins"),
                ("unbuilt a", "2 pages of https://a.test"),
            ]
        );
        assert_eq!((l.count(), shown.tab), ((3, 3), Tab::Gaps));
        feed.remove(&gap("https://a.test", "unbuilt v", 1).key());
        l.fold(&feed);
        l.filter(&Words::of("BUILT A"));
        assert_eq!((l.count(), l.view(room(5)).total), ((2, 1), 1));
        l.filter(&Words::default());
        feed.upsert(gap("https://a.test", "unbuilt a", 5));
        feed.remove(&gap("https://b.test", "unbuilt z", 1).key());
        feed.remove(&gap("https://a.test", "unbuilt z", 3).key());
        l.fold(&feed);
        let rows: Vec<String> = l.view(room(5)).rows.into_iter().map(|r| r.sub).collect();
        assert_eq!(rows, ["5 pages of https://a.test"]);
    }

    /// A slot opens its construct's detail, which states every origin that crossed it; the list's filters are
    /// refused, and the detail goes back to the list.
    #[test]
    fn a_constructs_detail() {
        let (mut feed, mut l) = (Feed::default(), GapList::default());
        feed.upsert(gap("https://a.test", "unbuilt a", 2));
        feed.upsert(gap("https://b.test", "unbuilt a", 1));
        l.fold(&feed);
        let shown = l.view(room(3));
        assert!(l.act(PanelIntent::Sort, &shown).is_err());
        assert!(
            l.act(PanelIntent::Row(1), &shown).is_err(),
            "slot 1 showed nothing"
        );
        l.act(PanelIntent::Row(0), &shown).unwrap();
        let d = l.view(room(40)).detail.expect("the detail is shown");
        assert_eq!(d.title, "unbuilt a");
        let origins: Vec<&str> = d
            .lines
            .iter()
            .filter(|x| x.label == "origin")
            .map(|x| x.value.as_str())
            .collect();
        assert_eq!(origins, ["https://a.test", "https://b.test"]);
        let shown = l.view(room(3));
        assert!(l.act(PanelIntent::Grant, &shown).is_err());
        l.act(PanelIntent::List, &shown).unwrap();
        assert_eq!(l.view(room(3)).detail, None);
    }
}
