//! The solver panel's Gaps list as the zone keeps it: what pages came to that is not built, folded from the record store's feed as
//! it lands, one row for each with the origins of those pages, and with what of them where it is about several things of a page. The panel's head counts them on every tab, so what was found on a page
//! that came to one is never read as complete. What a visit comes to stands first, and each kind in the order the zone first learned
//! them, so the first can be told apart from the ones that may be its consequences.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use apiclient_view::surface::{BROWSER, Change, Feed, GapRow, Row, RowKey};

use crate::panel_state::{Count, Detail, PanelIntent, PanelState, RowRef, RowTone, RowView, Tab};
use crate::record_detail::{DetailLine, Lines};
use crate::record_row::counted;
use crate::text_filter::Words;

/// One construct: the order the zone first learned it in, and its row in each partition that crossed it, for each thing that it is about there.
#[derive(Debug)]
struct Crossed {
    learned: u64,
    rows: BTreeMap<(String, String), GapRow>,
}

impl Crossed {
    /// The origins, each with how many of its pages came to it at least, and whether one did on the visit.
    fn origins(&self) -> BTreeMap<&str, (u64, bool)> {
        let mut all = BTreeMap::new();
        for ((partition, _), row) in &self.rows {
            let (pages, on_visit) = all.entry(&partition[..]).or_insert((0, false));
            *pages = row.reached.max(*pages);
            *on_visit |= row.on_visit;
        }
        all
    }

    /// What it is about, where that is one of several things.
    fn about(&self) -> BTreeSet<&str> {
        let all = self.rows.keys().map(|(_, of)| &of[..]);
        all.filter(|of| !of.is_empty()).collect()
    }
}

/// How many of these a row names.
const NAMED: usize = 8;

#[derive(Debug, Default)]
pub struct GapList {
    /// The feed revision folded.
    seen: u64,
    learned: u64,
    /// By their words.
    constructs: HashMap<String, Crossed>,
    /// The constructs in the order the zone first learned them.
    order: BTreeMap<u64, String>,
    words: Words,
    /// The construct whose detail is shown.
    detail: Option<String>,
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
                    let message = &g.construct.message;
                    let c = match self.constructs.get_mut(message) {
                        Some(c) => c,
                        None => {
                            self.learned += 1;
                            self.order.insert(self.learned, message.clone());
                            self.constructs.entry(message.clone()).or_insert(Crossed {
                                learned: self.learned,
                                rows: BTreeMap::new(),
                            })
                        }
                    };
                    let of = g.construct.of.clone();
                    c.rows.insert((g.partition.clone(), of), g);
                    any = true;
                }
                Change::Removed(RowKey::Gap(partition, construct)) => {
                    if let Some(c) = self.constructs.get_mut(&construct.message) {
                        c.rows.remove(&(partition, construct.of));
                        if c.rows.is_empty() {
                            let learned = c.learned;
                            self.constructs.remove(&construct.message);
                            self.order.remove(&learned);
                        }
                    }
                    any = true;
                }
                Change::Upsert(_) | Change::Removed(_) => {}
            }
        }
        self.seen = feed.revision();
        any
    }

    pub fn filter(&mut self, words: &Words) {
        if self.words != *words {
            self.words = words.clone();
        }
    }

    /// How many distinct constructs runs crossed, and how many of them the filter passes.
    pub fn count(&self) -> Count {
        (self.order.len(), self.passing().count())
    }

    /// The constructs the filter passes, in order.
    fn passing(&self) -> impl Iterator<Item = &String> {
        let of = |on_visit| {
            let all = self.order.values();
            all.filter(move |c| self.is_on_visit(c) == on_visit)
        };
        let words = |c: &String| {
            let all = self.constructs[c].about().into_iter();
            let all: Vec<&str> = all.chain([&c[..]]).collect();
            all.join("\n").to_lowercase()
        };
        { of(true).chain(of(false)) }.filter(move |c| self.words.pass(&words(c)))
    }

    fn is_on_visit(&self, c: &str) -> bool {
        self.constructs[c].rows.values().any(|r| r.on_visit)
    }

    fn detail_lines(&self, c: &str) -> Vec<DetailLine> {
        let mut l = Lines::default();
        let of = self.constructs.get(c);
        let origins = of.map(Crossed::origins).unwrap_or_default();
        let is_own = origins.contains_key(BROWSER);
        l.heading(if is_own {
            "Not as it should be"
        } else {
            "Not built"
        });
        l.field("what", c);
        for about in of.into_iter().flat_map(Crossed::about) {
            l.field("of", about);
        }
        let means = match is_own {
            true => {
                "the browser goes on without this, so a page may show less to it than to the person's other browsers"
            }
            false => {
                "a page came to this, which the browser does not have yet, so what lay behind it on that path was not seen"
            }
        };
        l.field("means", means);
        if is_own {
            return l.0;
        }
        for (partition, (pages, on_visit)) in origins {
            l.field("origin", partition);
            l.field("pages", &pages.to_string());
            let path = match on_visit {
                true => "the one that a visit takes",
                false => "not the one that a visit takes",
            };
            l.field("path", path);
        }
        l.0
    }

    fn row(&self, c: &str) -> RowView {
        let of = &self.constructs[c];
        let (origins, about) = (of.origins(), of.about());
        let (first, _) = { origins.first_key_value() }.expect("a construct holds a row");
        let pages: u64 = origins.values().map(|(pages, _)| pages).sum();
        let at = match origins.len() {
            1 => (*first).to_owned(),
            n => format!("{n} origins"),
        };
        let on = match self.is_on_visit(c) {
            true => ", on the visit",
            false => "",
        };
        let whence = match *first == BROWSER {
            true => format!("of {BROWSER}"),
            false => format!("{} of {at}{on}", counted(pages, "page")),
        };
        let mut said: Vec<&str> = about.iter().copied().take(NAMED).collect();
        let more = format!("{} more", about.len().saturating_sub(NAMED));
        if about.len() > NAMED {
            said.push(&more);
        }
        let mut sub = said.join(", ");
        if !sub.is_empty() {
            sub += " \u{B7} ";
        }
        RowView {
            fields: Vec::new(),
            reach: None,
            key: RowRef::Gap(c.to_owned()),
            lead: String::new(),
            main: c.to_owned(),
            sub: sub + &whence,
            mark: None,
            tone: RowTone::Plain,
        }
    }

    /// The panel's state.
    pub fn view(&self) -> PanelState {
        let rows: Vec<RowView> = self.passing().map(|c| self.row(c)).collect();
        let detail = self.detail.as_ref().map(|c| {
            let lines = self.detail_lines(c);
            Detail {
                of: vec![RowRef::Gap(c.clone())],
                title: c.clone(),
                lines,
                gone: !self.constructs.contains_key(c),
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
            ..PanelState::of(Tab::Gaps, rows)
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
            }
            PanelIntent::List if !list_shown => self.detail = None,
            PanelIntent::Row(_) | PanelIntent::List => {
                return Err("the panel showed the other view".to_owned());
            }
            PanelIntent::Copy(_)
            | PanelIntent::Open
            | PanelIntent::Send
            | PanelIntent::Compose
            | PanelIntent::Line(_)
            | PanelIntent::Choice(..) => {
                return Err("a gap's detail offers no such act".to_owned());
            }
            PanelIntent::Sort | PanelIntent::Attacker => {
                return Err("the Gaps list has one order".to_owned());
            }
            PanelIntent::Tab(_)
            | PanelIntent::Filter
            | PanelIntent::FilterClear
            | PanelIntent::Switch(_) => {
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
    use apiclient_view::surface::Construct;

    use super::*;

    /// What a construct is about stands behind its words and a colon.
    fn gap(partition: &str, message: &str, reached: u64) -> Row {
        let (message, of) = message.split_once(": ").unwrap_or((message, ""));
        Row::Gap(GapRow {
            partition: partition.to_owned(),
            construct: Construct {
                message: message.to_owned(),
                of: of.to_owned(),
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
        let shown = l.view();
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
        assert_eq!((l.count(), l.view().rows.len()), ((2, 1), 1));
        l.filter(&Words::default());
        feed.upsert(gap("https://a.test", "unbuilt a", 5));
        feed.remove(&gap("https://b.test", "unbuilt z", 1).key());
        feed.remove(&gap("https://a.test", "unbuilt z", 3).key());
        l.fold(&feed);
        let rows: Vec<String> = l.view().rows.into_iter().map(|r| r.sub).collect();
        assert_eq!(rows, ["5 pages of https://a.test"]);
    }

    /// One that several things of a page come to is one row, which names them, each found by its name.
    #[test]
    fn a_construct_names_what_it_is_about() {
        let (mut feed, mut l) = (Feed::default(), GapList::default());
        feed.upsert(gap("https://a.test", "hears: wheel", 2));
        feed.upsert(gap("https://a.test", "hears: blur", 1));
        feed.upsert(gap("https://b.test", "hears: blur", 1));
        l.fold(&feed);
        let shown = l.view();
        let [row] = &shown.rows[..] else {
            panic!("one row: {:?}", shown.rows);
        };
        assert_eq!(row.sub, "blur, wheel \u{B7} 3 pages of 2 origins");
        assert_eq!(l.count(), (1, 1));
        l.filter(&Words::of("wheel"));
        assert_eq!(l.count(), (1, 1));
        l.filter(&Words::default());
        l.act(PanelIntent::Row(0), &shown).unwrap();
        let lines = l.view().detail.expect("it is shown").lines;
        let of: Vec<&str> = { lines.iter() }
            .filter(|line| line.label == "of")
            .map(|line| &line.value[..])
            .collect();
        assert_eq!(of, ["blur", "wheel"]);
        for kind in ["click", "copy", "cut", "drag", "drop", "focus", "input"] {
            feed.upsert(gap("https://a.test", &format!("hears: {kind}"), 1));
        }
        l.fold(&feed);
        let sub = l.view().rows.remove(0).sub;
        assert!(sub.contains("input, 1 more \u{B7} 3 pages"), "{sub}");
    }

    /// A slot opens its construct's detail, which states every origin that crossed it; the list's filters are
    /// refused, and the detail goes back to the list.
    #[test]
    fn a_constructs_detail() {
        let (mut feed, mut l) = (Feed::default(), GapList::default());
        feed.upsert(gap("https://a.test", "unbuilt a", 2));
        feed.upsert(gap("https://b.test", "unbuilt a", 1));
        l.fold(&feed);
        let shown = l.view();
        assert!(l.act(PanelIntent::Sort, &shown).is_err());
        assert!(
            l.act(PanelIntent::Row(1), &shown).is_err(),
            "slot 1 showed nothing"
        );
        l.act(PanelIntent::Row(0), &shown).unwrap();
        let d = l.view().detail.expect("the detail is shown");
        assert_eq!(d.title, "unbuilt a");
        let origins: Vec<&str> = d
            .lines
            .iter()
            .filter(|x| x.label == "origin")
            .map(|x| x.value.as_str())
            .collect();
        assert_eq!(origins, ["https://a.test", "https://b.test"]);
        let shown = l.view();
        assert!(l.act(PanelIntent::Sort, &shown).is_err());
        l.act(PanelIntent::List, &shown).unwrap();
        assert_eq!(l.view().detail, None);
    }
}
