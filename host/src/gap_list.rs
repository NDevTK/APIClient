//! The solver panel's Gaps list as the zone keeps it: every DFAIL construct a run crossed (solver/gap_report.h),
//! folded from the record store's feed as it lands, one row per construct with the origins whose instances
//! crossed it. A release run continues past a DFAIL on its release arm, so what it computed after the site rests
//! on unbuilt code; the panel's head counts the constructs on every tab and the toolbar beside the records and
//! findings, so a surface that crossed one is never read as complete. Rows stand in the order the zone first
//! learned each construct, which within an instance is gap_report's first-reach order, so the first can be told
//! apart from the ones that may be its consequences.

use std::collections::{BTreeMap, HashMap};

use apiclient_view::surface::{Change, Construct, Feed, GapRow, Row, RowKey};

use crate::panel_document::{
    self, Count, Detail, PanelIntent, PanelState, Room, RowRef, RowTone, RowView, Tab,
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

/// A construct's message for a reader: one a site composes at run time is known by its format, whose conversions
/// (C23 §7.23.6.1 The fprintf function) stand for text the gap's identity leaves out. The space flag is
/// not read, since a message no run composes may hold a percent sign before a space.
fn said(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let conversion = &rest[at + 1..];
        if let Some(after) = conversion.strip_prefix('%') {
            out.push('%');
            rest = after;
            continue;
        }
        let modifiers = conversion.trim_start_matches(|c: char| "-+#0123456789.*hljzt".contains(c));
        match modifiers
            .chars()
            .next()
            .filter(|c| "diouxXfFeEgGaAcsp".contains(*c))
        {
            Some(c) => {
                out.push('\u{2026}');
                rest = &modifiers[c.len_utf8()..];
            }
            None => {
                out.push('%');
                rest = conversion;
            }
        }
    }
    out + rest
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
        self.order.values().filter(|c| {
            let text = format!("{}\n{}", c.site_file, c.message).to_lowercase();
            self.words.pass(&text)
        })
    }

    fn detail_lines(&self, c: &Construct, columns: usize) -> Vec<DetailLine> {
        let mut l = Lines::new(columns);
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
            lead: String::new(),
            main: said(&c.message),
            sub: format!(
                "{}:{} \u{B7} crossed {} in {at}",
                c.site_file,
                first.site_line,
                counted(crossings, "time")
            ),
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
        let n = panel_document::lines(room.slots);
        let detail = self.detail.as_ref().map(|c| {
            let lines = self.detail_lines(c, room.columns);
            let first = self.detail_first.min(lines.len().saturating_sub(1));
            Detail {
                title: said(&c.message),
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

    /// A message a site composes at run time reads with its conversions left out, and a percent sign that is none stays.
    #[test]
    fn a_formats_conversions() {
        assert_eq!(
            said("no %s for `%.*s` (%-4zu), 5%% of 10%"),
            "no \u{2026} for `\u{2026}` (\u{2026}), 5% of 10%"
        );
        assert_eq!(said("100% unbuilt"), "100% unbuilt");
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
        let shown = l.view(room(5));
        let rows: Vec<(&str, &str)> = shown
            .rows
            .iter()
            .map(|r| (r.main.as_str(), r.sub.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                ("unbuilt z", "z.c:7 \u{B7} crossed 4 times in 2 origins"),
                (
                    "unbuilt a",
                    "a.c:7 \u{B7} crossed 2 times in https://a.test"
                ),
            ]
        );
        assert_eq!((l.count(), shown.tab), ((2, 2), Tab::Gaps));
        l.filter(&Words::of("A.C"));
        assert_eq!((l.count(), l.view(room(5)).total), ((2, 1), 1));
        l.filter(&Words::default());
        feed.upsert(gap("https://a.test", "a.c", "unbuilt a", 5));
        feed.remove(&gap("https://b.test", "z.c", "unbuilt z", 1).key());
        feed.remove(&gap("https://a.test", "z.c", "unbuilt z", 3).key());
        l.fold(&feed);
        let rows: Vec<String> = l.view(room(5)).rows.into_iter().map(|r| r.sub).collect();
        assert_eq!(rows, ["a.c:7 \u{B7} crossed 5 times in https://a.test"]);
    }

    /// A slot opens its construct's detail, which states every origin that crossed it; the list's filters are
    /// refused, and the detail goes back to the list.
    #[test]
    fn a_constructs_detail() {
        let (mut feed, mut l) = (Feed::default(), GapList::default());
        feed.upsert(gap("https://a.test", "a.c", "unbuilt a", 2));
        feed.upsert(gap("https://b.test", "a.c", "unbuilt a", 1));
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
