//! The solver panel's Gaps list as the zone keeps it: every DFAIL construct a run crossed (solver/gap_report.h),
//! folded from the record store's feed as it lands, one row per construct with the origins whose instances
//! crossed it. A release run continues past a DFAIL on its release arm, so what it computed after the site rests
//! on unbuilt code; the panel's head counts the constructs on every tab and the toolbar beside the records and
//! findings, so a surface that crossed one is never read as complete. Rows stand in the order the zone first
//! learned each construct, which within an instance is gap_report's first-reach order, so the first can be told
//! apart from the ones that may be its consequences.

use std::collections::{BTreeMap, HashMap};

use apiclient_view::surface::{Change, Construct, Feed, GapRow, Row, RowKey};

use crate::panel_document::{self, Detail, PanelIntent, PanelState, RowRef, RowView, Tab};
use crate::record_detail::{DetailLine, Lines};
use crate::surface_list::{Paged, page};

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
        if self.first >= self.order.len() {
            self.first = self.order.len().saturating_sub(1);
        }
        any
    }

    /// How many distinct constructs runs crossed.
    pub fn count(&self) -> usize {
        self.order.len()
    }

    fn detail_lines(&self, c: &Construct) -> Vec<DetailLine> {
        let mut l = Lines::default();
        l.heading("Engine gap");
        l.field("site file", &c.site_file);
        l.field("message", &c.message);
        l.field(
            "means",
            "a release run continued past this unbuilt site, so what it computed after the site rests on code \
             the engine does not have yet",
        );
        let rows = self.constructs.get(c).map(|x| &x.rows);
        for r in rows.into_iter().flat_map(BTreeMap::values) {
            l.heading("Crossed");
            l.field("origin", &r.partition);
            l.field("site line", &r.site_line.to_string());
            l.field("crossings", &r.reached.to_string());
        }
        l.0
    }

    fn row(&self, c: &Construct) -> RowView {
        let rows = &self.constructs[c].rows;
        let first = rows.values().next().expect("a construct holds a row");
        let crossings: u64 = rows.values().map(|r| r.reached).sum();
        let at = match rows.len() {
            1 => first.partition.clone(),
            n => format!("{n} origins"),
        };
        RowView {
            key: RowRef::Gap(c.clone()),
            tag: "GAP",
            tag_class: "gap",
            origin: format!("{}:{}", c.site_file, first.site_line),
            method: "DFAIL".to_owned(),
            address: c.message.clone(),
            facts: format!("crossed {crossings} times in {at}"),
            chosen: false,
        }
    }

    /// The panel's state with `slots` row slots.
    pub fn view(&self, slots: usize) -> PanelState {
        let rows: Vec<RowView> = self
            .order
            .values()
            .skip(self.first)
            .take(slots)
            .map(|c| self.row(c))
            .collect();
        let n = panel_document::lines(slots);
        let detail = self.detail.as_ref().map(|c| {
            let lines = self.detail_lines(c);
            let first = self.detail_first.min(lines.len().saturating_sub(1));
            Detail {
                title: format!("{}: {}", c.site_file, c.message),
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
            tab: Tab::Gaps,
            refused: 0,
            gaps: self.count(),
            parked: 0,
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

    /// The person's `intent` on the Gaps list that showed `seen` in `slots` slots, validated against it.
    pub fn act(
        &mut self,
        intent: PanelIntent,
        seen: &PanelState,
        slots: usize,
    ) -> Result<(), String> {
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
                return Err("a gap's detail offers no such act".to_owned());
            }
            PanelIntent::Class(_)
            | PanelIntent::Fact(_)
            | PanelIntent::Sort(_)
            | PanelIntent::Where
            | PanelIntent::WhereClear => {
                return Err("the Gaps list shows no filters".to_owned());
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

    fn gap(partition: &str, file: &str, message: &str, reached: u64) -> Row {
        Row::Gap(GapRow {
            partition: partition.to_owned(),
            construct: Construct {
                site_file: file.to_owned(),
                message: message.to_owned(),
            },
            site_line: 7,
            reached,
        })
    }

    /// Constructs list in the order the zone first learned them, a construct crossed in two origins once with
    /// both; a restated count replaces its row, and a construct leaves with its last row.
    #[test]
    fn constructs_fold_in_learned_order() {
        let (mut feed, mut l) = (Feed::default(), GapList::default());
        feed.upsert(gap("https://b.test", "z.c", "unbuilt z", 1));
        feed.upsert(gap("https://a.test", "a.c", "unbuilt a", 2));
        feed.upsert(gap("https://a.test", "z.c", "unbuilt z", 3));
        assert!(l.fold(&feed));
        assert!(!l.fold(&feed), "an unchanged feed is no change");
        let shown = l.view(5);
        let rows: Vec<(&str, &str, &str)> = shown
            .rows
            .iter()
            .map(|r| (r.address.as_str(), r.origin.as_str(), r.facts.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("unbuilt z", "z.c:7", "crossed 4 times in 2 origins"),
                ("unbuilt a", "a.c:7", "crossed 2 times in https://a.test"),
            ]
        );
        assert_eq!((l.count(), shown.gaps, shown.tab), (2, 2, Tab::Gaps));
        feed.upsert(gap("https://a.test", "a.c", "unbuilt a", 5));
        feed.remove(&gap("https://b.test", "z.c", "unbuilt z", 1).key());
        feed.remove(&gap("https://a.test", "z.c", "unbuilt z", 3).key());
        l.fold(&feed);
        let rows: Vec<String> = l.view(5).rows.into_iter().map(|r| r.facts).collect();
        assert_eq!(rows, ["crossed 5 times in https://a.test"]);
    }

    /// A slot opens its construct's detail, which states every origin that crossed it; the list's filters are
    /// refused, and the detail goes back to the list.
    #[test]
    fn a_constructs_detail() {
        let (mut feed, mut l) = (Feed::default(), GapList::default());
        feed.upsert(gap("https://a.test", "a.c", "unbuilt a", 2));
        feed.upsert(gap("https://b.test", "a.c", "unbuilt a", 1));
        l.fold(&feed);
        let shown = l.view(3);
        assert!(
            l.act(PanelIntent::Sort(panel_document::Sort::Method), &shown, 3)
                .is_err()
        );
        assert!(
            l.act(PanelIntent::Row(1), &shown, 3).is_err(),
            "slot 1 showed nothing"
        );
        l.act(PanelIntent::Row(0), &shown, 3).unwrap();
        let d = l.view(40).detail.expect("the detail is shown");
        assert_eq!(d.title, "a.c: unbuilt a");
        let origins: Vec<&str> = d
            .lines
            .iter()
            .filter(|x| x.label == "origin")
            .map(|x| x.value.as_str())
            .collect();
        assert_eq!(origins, ["https://a.test", "https://b.test"]);
        let shown = l.view(3);
        assert!(l.act(PanelIntent::Grant, &shown, 3).is_err());
        l.act(PanelIntent::List, &shown, 3).unwrap();
        assert_eq!(l.view(3).detail, None);
    }
}
