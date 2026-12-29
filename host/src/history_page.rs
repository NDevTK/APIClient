//! The list of the pages that the person visited, in a tab: a document of the browser's own (own_page.rs), so that a title that a site wrote
//! is drawn by a process that has nothing. A press on a link of it comes back as an address with a word behind `#`, which names a row of the
//! list as it was given last, and nothing else.
//!
//! Residual. Not covered: a search in the list, which the address bar has; a visit for each time of a page, of which the last alone is shown; and
//! a row that opens in a tab of its own by Ctrl or the middle button. The next diff builds: the last, from the press that the window heard.
//! Absence shows as: Ctrl and a press that leave the list.

use apiclient_sandbox::pump::Pump;

use crate::history_store::HistoryStore;
use crate::own_page::{OwnPage, Plain, Written};
use crate::solving::Solving;

const ADDRESS: &str = "https://history.invalid/";
const DOCUMENT: &str = concat!(
    "<!doctype html><meta charset=utf-8><title>History</title><style>",
    include_str!("own_page/list.css"),
    "</style><body></body>"
);

/// How many pages are on one side of the list.
const SIDE: usize = 150;

/// How long ago the visits below a heading were, in seconds.
const AGES: [(u64, &str); 4] = [
    (60 * 60, "The last hour"),
    (24 * 60 * 60, "The last 24 hours"),
    (7 * 24 * 60 * 60, "The last 7 days"),
    (u64::MAX, "Before that"),
];

pub struct HistoryPage {
    pub own: OwnPage,
    /// How many pages stand before the first of the list.
    first: usize,
    /// It asks whether all of it is to go.
    is_asking: bool,
    /// What it was given last, and by how many lists before. The links name its rows, whose addresses are kept with it.
    given: Given,
    count: u64,
    late: Option<Given>,
}

/// A list with what is asked beside it.
#[derive(Default, PartialEq, Eq)]
struct Given {
    rows: Vec<String>,
    body: String,
    /// Whether it asks if all of it is to go, which it does by an answer to that alone.
    is_question: bool,
}

/// What the person asks of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Goes(String),
    Forgets(String),
    /// Another side of the list was chosen, or whether all of it goes is asked.
    Turns,
    /// All of it goes, with the tabs of the last session.
    Clears,
    /// What the sites keep is to be shown in its place.
    SiteData,
}

impl Default for HistoryPage {
    fn default() -> HistoryPage {
        HistoryPage {
            own: OwnPage::of(Written {
                name: "history",
                address: ADDRESS,
                document: DOCUMENT,
            }),
            first: 0,
            is_asking: false,
            given: Given::default(),
            count: 0,
            late: None,
        }
    }
}

impl HistoryPage {
    /// Its process ended.
    pub fn ended(&mut self) {
        self.own.ended();
        self.given = Given::default();
    }

    /// No tab before the person has it.
    pub fn leaves(&mut self, solving: &mut Solving) {
        if self.own.leaves(solving) {
            (self.first, self.is_asking, self.late) = (0, false, None);
            self.given = Given::default();
        }
    }

    /// Has it show the pages in an area of this size.
    pub fn show(
        &mut self,
        (pump, solving): (&Pump, &mut Solving),
        history: &HistoryStore,
        size: ([u32; 2], f64),
        now: u64,
    ) {
        if self.own.stands((pump, solving), size) {
            let new = body(history, (self.first, self.is_asking), now);
            if new != self.given {
                self.late = Some(new);
            }
            self.goes_on(solving);
        }
    }

    /// Gives it the list that waits, once it is through with the one before.
    pub fn goes_on(&mut self, solving: &mut Solving) {
        if self.late.is_some() && self.own.is_ready(solving) {
            self.given = self.late.take().expect("just seen");
            self.count += 1;
            let markup = self.given.body.replace(MARK, &self.count.to_string());
            self.own.fill(solving, vec![("", vec![markup])], "");
        }
    }

    /// What the words of a link ask. None for those of no link of the list that is there.
    pub fn asked(&mut self, words: &str) -> Option<Asked> {
        let (count, word) = words.split_once('-')?;
        if count.parse() != Ok(self.count) {
            return None;
        }
        let row = |at: &str| self.given.rows.get(at.parse::<usize>().ok()?).cloned();
        match word {
            "all" => self.is_asking = true,
            "keep" => self.is_asking = false,
            "data" => return Some(Asked::SiteData),
            "clear" if self.given.is_question => {
                (self.first, self.is_asking) = (0, false);
                return Some(Asked::Clears);
            }
            "newer" => self.first = self.first.saturating_sub(SIDE),
            "older" if self.given.rows.len() == SIDE => self.first += SIDE,
            _ => {
                return match word.split_at_checked(2)? {
                    ("go", at) => row(at).map(Asked::Goes),
                    ("no", at) => row(at).map(Asked::Forgets),
                    _ => None,
                };
            }
        }
        Some(Asked::Turns)
    }
}

/// What stands for the number of the list in its links until it is given.
const MARK: &str = "\u{1}";

/// The way to the other list: site_data_page.rs.
const DATA: &str = "<a href='#\u{1}-data'>Cookies and site data</a>";

/// One side of the list.
fn body(history: &HistoryStore, (first, is_asking): (usize, bool), now: u64) -> Given {
    let mut all: Vec<_> = history.pages().collect();
    all.sort_by_key(|(_, page)| std::cmp::Reverse(page.last()));
    let count = all.len();
    let side: Vec<_> = all.into_iter().skip(first).take(SIDE).collect();
    let mut body = "<h1>History</h1>".to_owned();
    if side.is_empty() {
        body.push_str(&format!(
            "<p>The pages that you visit in this window will stand here.</p><div class=pages>{DATA}</div>"
        ));
    } else if is_asking {
        body.push_str(&format!(
            "<div class=ask><p>Remove all {count} pages with their visits, and the tabs of the last session? Cookies and what sites keep stay, as does the zoom of each site.</p><div class=pages><a href='#{MARK}-clear'>Remove all</a><a href='#{MARK}-keep'>Keep them</a></div></div>"
        ));
    } else {
        body.push_str(&format!(
            "<div class=pages><a href='#{MARK}-all'>Remove all\u{2026}</a>{DATA}</div>"
        ));
    }
    let mut under = "";
    for (at, (address, page)) in side.iter().enumerate() {
        let age = now.saturating_sub(page.last());
        let (_, head) = AGES
            .iter()
            .find(|(most, _)| age <= *most)
            .expect("the last is of any age");
        if *head != under {
            under = head;
            body.push_str(&format!("<h2>{head}</h2>"));
        }
        let title = if page.title.is_empty() {
            address
        } else {
            &page.title[..]
        };
        body.push_str(&format!(
            "<div class=row><i>{}</i><a class=page href='#{MARK}-go{at}'><b>{}</b><span>{}</span></a><a class=gone href='#{MARK}-no{at}'>Remove</a></div>",
            ago(age),
            Plain(title),
            Plain(address),
        ));
    }
    let turns = [
        (first > 0, "newer", "Newer"),
        (first + SIDE < count, "older", "Older"),
    ];
    let turns = turns.iter().filter(|(is, ..)| *is);
    let turns: String = turns
        .map(|(_, word, says)| format!("<a href='#{MARK}-{word}'>{says}</a>"))
        .collect();
    if !turns.is_empty() {
        body.push_str(&format!("<div class=pages>{turns}</div>"));
    }
    let addresses = side.into_iter().map(|(address, _)| address.to_owned());
    Given {
        rows: addresses.collect(),
        body,
        is_question: is_asking,
    }
}

/// How long ago so many seconds are.
pub fn ago(seconds: u64) -> String {
    let (count, of) = match seconds {
        0..60 => return "now".to_owned(),
        60..3600 => (seconds / 60, "minute"),
        3600..86_400 => (seconds / 3600, "hour"),
        _ => (seconds / 86_400, "day"),
    };
    let more = if count == 1 { "" } else { "s" };
    format!("{count} {of}{more} ago")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_asked_for_by_its_number_alone() {
        let path = std::env::temp_dir().join(format!("history-page-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut history = HistoryStore::at(&path, 0);
        for at in 0..SIDE as u64 + 1 {
            history.visits(&format!("https://a.test/{at}"), false, at);
        }
        history.is_titled("https://a.test/150", "<b>one</b>");
        std::fs::remove_file(&path).expect("it was written");
        let mut page = HistoryPage::default();
        let given = |page: &mut HistoryPage, now| {
            page.given = body(&history, (page.first, page.is_asking), now);
            page.count += 1;
            page.given.body.clone()
        };
        let first = given(&mut page, 150 + 7200);
        assert!(first.contains("<h2>The last 24 hours</h2>"));
        assert!(first.contains("<i>2 hours ago</i>"));
        assert!(first.contains("<b>&lt;b&gt;one&lt;/b&gt;</b><span>https://a.test/150</span>"));
        assert!(first.contains("-older'") && !first.contains("-newer'"));
        let asked = |page: &mut HistoryPage, word: &str| page.asked(word);
        let there = "https://a.test/149".to_owned();
        assert_eq!(asked(&mut page, "1-go1"), Some(Asked::Goes(there.clone())));
        assert_eq!(asked(&mut page, "1-no1"), Some(Asked::Forgets(there)));
        for word in ["2-go1", "1-go150", "1-newest", "go1", "1-g"] {
            assert_eq!(asked(&mut page, word), None, "{word}");
        }
        assert_eq!(asked(&mut page, "1-older"), Some(Asked::Turns));
        let second = given(&mut page, 150);
        assert!(second.contains("https://a.test/0<") && second.contains("-newer'"));
        assert_eq!(asked(&mut page, "2-older"), None);
        // All of it goes by a second press alone.
        assert_eq!(asked(&mut page, "2-clear"), None);
        assert_eq!(asked(&mut page, "2-all"), Some(Asked::Turns));
        assert_eq!(asked(&mut page, "2-clear"), None, "nobody was asked yet");
        let third = given(&mut page, 150);
        assert!(third.contains("Cookies and what sites keep stay") && third.contains("-keep'"));
        assert_eq!(asked(&mut page, "3-clear"), Some(Asked::Clears));
    }
}
