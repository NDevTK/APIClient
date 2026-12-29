//! The list of the pages that the person visited (own_list.rs).
//!
//! Residual. Not covered: a visit for each time of a page, of which the last alone is shown. The next diff builds: a row for each. Absence shows
//! as: a page that was read each day of a week and stands under the last alone.

use apiclient_seal::profile_files::Standing;

use crate::history_store::HistoryStore;
use crate::own_list::{Given, MARK, OwnList, Turned, ago};
use crate::own_page::Plain;

/// How many pages are on one side of the list.
const SIDE: usize = 150;

/// How long ago the visits below a heading were, in seconds.
const AGES: [(u64, &str); 4] = [
    (60 * 60, "The last hour"),
    (24 * 60 * 60, "The last 24 hours"),
    (7 * 24 * 60 * 60, "The last 7 days"),
    (u64::MAX, "Before that"),
];

/// What is wrong with the files of the visits, or of the tabs of the last session.
fn wrong(standing: Standing) -> &'static str {
    match standing {
        Standing::Kept => "",
        Standing::Unopened => {
            "<div class='how wrong'>The pages that you visited before, or the tabs of the last session, are in a file that could not be opened. It stays as it is, and what you visit now is forgotten when the browser closes. \u{201c}Remove all\u{201d} deletes it.</div>"
        }
        Standing::NoKey => {
            "<div class='how wrong'>Your system gives no key for the pages that you visit, so they are forgotten when the browser closes.</div>"
        }
        Standing::Failing => {
            "<div class='how wrong'>The disk did not take what was written last of the pages that you visit.</div>"
        }
    }
}

/// One side of the list. `kept`: how the files of the visits and of the last tabs stand.
pub fn body(history: &HistoryStore, kept: [Standing; 2], turned: Turned, now: u64) -> Given {
    let Turned { first, is_asking } = turned;
    let mut all: Vec<_> = history.pages().collect();
    all.sort_by_key(|(_, page)| std::cmp::Reverse(page.last()));
    let count = all.len();
    let side: Vec<_> = all.into_iter().skip(first).take(SIDE).collect();
    let mut body = OwnList::History.head();
    let is_wrong = kept.into_iter().find(|of| *of != Standing::Kept);
    let is_wrong = is_wrong.unwrap_or(Standing::Kept);
    body.push_str(wrong(is_wrong));
    if side.is_empty() {
        body.push_str("<p>The pages that you visit in this window will stand here.</p>");
    }
    if is_asking {
        body.push_str(&format!(
            "<div class=ask><p>Remove all {count} pages with their visits, and the tabs of the last session? Cookies, site data and the zoom of each site stay.</p><div class=pages><a href='#{MARK}-clear'>Remove all</a><a href='#{MARK}-keep'>Keep them</a></div></div>"
        ));
    } else if count > 0 || is_wrong == Standing::Unopened {
        body.push_str(&format!(
            "<div class=pages><a href='#{MARK}-all'>Remove all\u{2026}</a></div>"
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
    let newer = (first > 0).then(|| first.saturating_sub(SIDE));
    let older = Some(first + SIDE).filter(|first| *first < count);
    let turns = [(newer, "newer", "Newer"), (older, "older", "Older")];
    let turns = turns.iter().filter(|(first, ..)| first.is_some());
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
        newer,
        older,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_side_has_its_pages_under_how_long_ago_they_were() {
        let mut history = HistoryStore::none();
        for at in 0..SIDE as u64 + 1 {
            history.visits(&format!("https://a.test/{at}"), false, at);
        }
        history.is_titled("https://a.test/150", "<b>one</b>");
        let given = |first, is_asking, now| {
            let turned = Turned { first, is_asking };
            super::body(&history, [Standing::Kept; 2], turned, now)
        };
        let Given { rows, body, .. } = given(0, false, 150 + 7200);
        assert_eq!((rows.len(), &rows[1][..]), (SIDE, "https://a.test/149"));
        assert!(body.contains("<h2>The last 24 hours</h2>"));
        assert!(body.contains("<i>2 hours ago</i>"));
        assert!(body.contains("<b>&lt;b&gt;one&lt;/b&gt;</b><span>https://a.test/150</span>"));
        assert!(body.contains("-older'") && !body.contains("-newer'"));
        let second = given(SIDE, false, 150);
        assert_eq!((second.newer, second.older), (Some(0), None));
        assert!(second.body.contains("https://a.test/0<") && second.body.contains("-newer'"));
        let asks = given(0, true, 150);
        assert!(asks.body.contains("Cookies, site data and") && asks.body.contains("-keep'"));
    }

    #[test]
    fn what_did_not_open_is_said_and_can_go() {
        let history = HistoryStore::none();
        let given = |kept| super::body(&history, kept, Turned::default(), 0).body;
        assert!(!given([Standing::Kept; 2]).contains("-all'"));
        let words = given([Standing::Kept, Standing::Unopened]);
        assert!(words.contains("could not be opened") && words.contains("-all'"));
        assert!(given([Standing::NoKey; 2]).contains("gives no key"));
    }
}
