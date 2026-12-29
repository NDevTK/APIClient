//! The lists of what the profile keeps, each in a tab: a document of the browser's own (own_page.rs), so that a title that a site wrote is drawn by a
//! process that has nothing. A press on a link of one comes back as an address with a word behind `#`, which names a row of the list as it was given
//! last, and nothing else. What each says is in its own file: history_page.rs, site_data_page.rs and site_settings_page.rs.
//!
//! Residual. Not covered: a search in a list, which the address bar has for the visits; and a row that opens in a tab of its own by Ctrl or the middle
//! button. The next diff builds: the last, from the press that the window heard. Absence shows as: Ctrl and a press that leave the list.

use apiclient_sandbox::pump::Pump;

use crate::own_page::{OwnPage, Written};
use crate::solving::{PageId, Solving};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnList {
    /// The pages that the person visited.
    History,
    /// The sites that keep something.
    SiteData,
    /// The sites that the person set something for.
    SiteSettings,
}

macro_rules! document {
    ($title:literal) => {
        concat!(
            "<!doctype html><meta charset=utf-8><title>",
            $title,
            "</title><style>",
            include_str!("own_page/list.css"),
            "</style><body></body>"
        )
    };
}

impl OwnList {
    pub const ALL: [OwnList; 3] = [OwnList::History, OwnList::SiteData, OwnList::SiteSettings];

    pub fn title(self) -> &'static str {
        match self {
            OwnList::History => "History",
            OwnList::SiteData => "Cookies and site data",
            OwnList::SiteSettings => "Site settings",
        }
    }

    fn written(self) -> Written {
        let (name, address, document) = match self {
            OwnList::History => ("history", "https://history.invalid/", document!("History")),
            OwnList::SiteData => (
                "site data",
                "https://site-data.invalid/",
                document!("Cookies and site data"),
            ),
            OwnList::SiteSettings => (
                "site settings",
                "https://site-settings.invalid/",
                document!("Site settings"),
            ),
        };
        Written {
            name,
            address,
            document,
        }
    }

    /// The head of the list, with the ways to the others.
    pub fn head(self) -> String {
        let mut head = format!("<h1>{}</h1><div class=pages>", self.title());
        for (at, of) in OwnList::ALL.into_iter().enumerate() {
            if of != self {
                head.push_str(&format!("<a href='#{MARK}-to{at}'>{}</a>", of.title()));
            }
        }
        head + "</div>"
    }
}

/// What stands for the number of the list in its links until it is given.
pub const MARK: &str = "\u{1}";

/// A list with what is asked beside it.
#[derive(Default, PartialEq, Eq)]
pub struct Given {
    /// What each row is of, in their order: `-go<n>` and `-no<n>` name them.
    pub rows: Vec<String>,
    pub body: String,
    /// Whether it asks if all of it is to go, which it does by an answer to that alone.
    pub is_question: bool,
    /// How many rows stand before those of the side before this one and of the one behind it, where there are such.
    pub newer: Option<usize>,
    pub older: Option<usize>,
}

/// What a list is to show.
#[derive(Clone, Copy, Default)]
pub struct Turned {
    /// How many rows stand before the first of it.
    pub first: usize,
    /// It asks whether all of it is to go.
    pub is_asking: bool,
}

pub struct ListPage {
    own: OwnPage,
    pub turned: Turned,
    /// What it was given last, and by how many lists before. The links name its rows, which are kept with it.
    given: Given,
    count: u64,
    late: Option<Given>,
}

/// What the person asks of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The page of a row is to be opened.
    Goes(String),
    /// What a row is of goes.
    Removes(String),
    RemovesAll,
    /// Another side of the list was chosen, or whether all of it goes is asked, or not any more.
    Turns,
    /// Another list is to be shown.
    To(OwnList),
    /// The solver goes on or off for the browser.
    Solves(bool),
    /// They saw what stands there before the first page, which may come now.
    GoesOn,
}

impl ListPage {
    pub fn of(list: OwnList) -> ListPage {
        ListPage {
            own: OwnPage::of(list.written()),
            turned: Turned::default(),
            given: Given::default(),
            count: 0,
            late: None,
        }
    }

    pub fn own(&self) -> &OwnPage {
        &self.own
    }

    pub fn own_mut(&mut self) -> &mut OwnPage {
        &mut self.own
    }

    pub fn page(&self) -> Option<PageId> {
        self.own.page()
    }

    /// Its process ended.
    pub fn ended(&mut self) {
        self.own.ended();
        self.given = Given::default();
    }

    /// No tab before the person has it.
    pub fn leaves(&mut self, solving: &mut Solving) {
        if self.own.leaves(solving) {
            (self.turned, self.late) = (Turned::default(), None);
            self.given = Given::default();
        }
    }

    /// Has it show this in an area of this size, or stand empty until it is known what.
    pub fn show(
        &mut self,
        (pump, solving): (&Pump, &mut Solving),
        size: ([u32; 2], f64),
        new: Option<Given>,
    ) {
        if self.own.stands((pump, solving), size) {
            if let Some(new) = new {
                self.late = Some(new).filter(|new| *new != self.given);
            }
            self.goes_on(solving);
        }
    }

    /// Gives it the list that waits, once it is through with the one before.
    pub fn goes_on(&mut self, solving: &mut Solving) {
        if self.late.is_some() && self.own.is_ready(solving) {
            let markup = self.takes();
            self.own.fill_whole(solving, &markup);
        }
    }

    fn takes(&mut self) -> String {
        self.given = self.late.take().expect("just seen");
        self.count += 1;
        self.given.body.replace(MARK, &self.count.to_string())
    }

    /// What the words of a link ask. None for those of no link of the list that is there.
    pub fn asked(&mut self, words: &str) -> Option<Asked> {
        let (count, word) = words.split_once('-')?;
        if count.parse() != Ok(self.count) {
            return None;
        }
        match word {
            "all" => self.turned.is_asking = true,
            "keep" => self.turned.is_asking = false,
            "clear" if self.given.is_question => {
                self.turned = Turned::default();
                return Some(Asked::RemovesAll);
            }
            "on" => return Some(Asked::GoesOn),
            "solves" => return Some(Asked::Solves(true)),
            "rests" => return Some(Asked::Solves(false)),
            "newer" => self.turned.first = self.given.newer?,
            "older" => self.turned.first = self.given.older?,
            _ => {
                let (what, at) = word.split_at_checked(2)?;
                let at: usize = at.parse().ok()?;
                let row = || self.given.rows.get(at).cloned();
                return match what {
                    "go" => row().map(Asked::Goes),
                    "no" => row().map(Asked::Removes),
                    "to" => OwnList::ALL.get(at).copied().map(Asked::To),
                    _ => None,
                };
            }
        }
        Some(Asked::Turns)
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

    fn given(page: &mut ListPage, rows: usize) -> String {
        page.late = Some(Given {
            rows: (0..rows).map(|at| at.to_string()).collect(),
            body: OwnList::History.head(),
            is_question: page.turned.is_asking,
            newer: page.turned.first.checked_sub(3),
            older: (rows == 3).then_some(page.turned.first + 3),
        });
        page.takes()
    }

    #[test]
    fn a_row_is_asked_for_by_its_number_alone_and_all_by_a_second_press() {
        let mut page = ListPage::of(OwnList::History);
        let head = given(&mut page, 3);
        assert!(head.contains("<a href='#1-to1'>Cookies and site data</a>"));
        assert!(!head.contains("-to0"));
        assert_eq!(page.asked("1-go1"), Some(Asked::Goes("1".to_owned())));
        assert_eq!(page.asked("1-no2"), Some(Asked::Removes("2".to_owned())));
        assert_eq!(page.asked("1-to2"), Some(Asked::To(OwnList::SiteSettings)));
        for word in [
            "2-go1", "1-go3", "1-to3", "1-newest", "go1", "1-g", "1-", "1-no", "1-clear",
        ] {
            assert_eq!(page.asked(word), None, "{word}");
        }
        assert_eq!(page.asked("1-older"), Some(Asked::Turns));
        assert_eq!(page.turned.first, 3);
        given(&mut page, 2);
        assert_eq!(page.asked("2-older"), None);
        assert_eq!(page.asked("2-newer"), Some(Asked::Turns));
        assert_eq!(page.turned.first, 0);
        assert_eq!(page.asked("2-all"), Some(Asked::Turns));
        assert_eq!(page.asked("2-clear"), None, "nobody was asked yet");
        given(&mut page, 2);
        assert_eq!(page.asked("3-clear"), Some(Asked::RemovesAll));
        assert!(!page.turned.is_asking && page.turned.first == 0);
    }
}
