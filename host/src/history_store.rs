//! The pages that the person visited, which the address bar proposes and the list of them shows: Chromium's HistoryBackend. The profile keeps
//! them in one file (apiclient_seal::profile_files) that grows by a line for each visit, and is written anew without what is of no use any more. Nothing of it leaves the machine,
//! and no renderer is told of it. How much a page may have it keep is in `Budget`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::MORE;
use apiclient_seal::profile_files::{Standing, StoreFile, With};

use crate::site;

const MAGIC: &str = "apiclient-history/1";

/// How long a visit is kept: ExpireHistoryBackend's 90 days, in seconds.
const KEPT: u64 = 90 * 24 * 60 * 60;

/// How long an address is that is kept: content::kMaxURLDisplayChars, all that a person would see of it.
const LONGEST_ADDRESS: usize = 32 * 1024;

/// How large the file is before it is written anew for the first time, and after that it is so once it is twice as large as then.
const ROOM: u64 = 256 * 1024;

/// What the history keeps of a tab without an act of the person's, whatever its page or its renderer says. Chrome 159 keeps each visit, and has
/// a page make two hundred entries in ten seconds and no more (NavigationRateLimiter), which is no bound for a disk. The entries of the tab, by
/// which the person goes back, are not held by this.
#[derive(Default)]
pub struct Budget {
    /// How many visits since the last act.
    visits: u32,
    /// How many titles the page of the last visit had, and since when it is loaded: HistoryTabHelper::TitleWasSet.
    titles: u32,
    loaded: Option<Instant>,
}

impl Budget {
    const VISITS: u32 = 10;
    /// history::kMaxTitleChanges, and GetTitleSettingWindow behind the load.
    const TITLES: u32 = 10;
    const TITLED: Duration = Duration::from_secs(5);

    /// The person did something in the tab.
    pub fn acts(&mut self) {
        self.visits = 0;
    }

    pub fn is_loaded(&mut self, now: Instant) {
        self.loaded = Some(now);
    }

    /// Whether the tab may have one more visit kept.
    pub fn has_visit(&mut self) -> bool {
        let is_one = self.visits < Self::VISITS;
        if is_one {
            *self = Budget {
                visits: self.visits + 1,
                ..Budget::default()
            };
        }
        is_one
    }

    /// Whether its page may have one more title kept.
    pub fn has_title(&mut self, now: Instant) -> bool {
        let is_late = |at| now.saturating_duration_since(at) >= Self::TITLED;
        let is_one = self.titles < Self::TITLES && !self.loaded.is_some_and(is_late);
        self.titles += u32::from(is_one);
        is_one
    }
}

/// The time by the clock of the machine, in seconds of 1970.
pub fn now() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

/// An address with all of its visits: URLRow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub title: String,
    /// The times of its visits, the last one last, and whether the person typed the address of each.
    pub visits: Vec<(u64, bool)>,
}

impl Page {
    pub fn last(&self) -> u64 {
        self.visits.last().map_or(0, |of| of.0)
    }

    pub fn typed(&self) -> usize {
        self.visits.iter().filter(|of| of.1).count()
    }
}

pub struct HistoryStore {
    file: StoreFile,
    all: Pages,
    /// How many bytes that has, and with how many it is written anew.
    size: u64,
    most: u64,
}

/// A line of the file: a visit with its time and whether the address was typed, or the title of an address.
enum Line<'a> {
    Visit(u64, bool, &'a str),
    Title(&'a str, &'a str),
}

impl Line<'_> {
    fn read(line: &str) -> Option<Line<'_>> {
        let (kind, rest) = line.split_once('\t')?;
        match kind {
            "visit" | "typed" => {
                let (time, address) = rest.split_once('\t')?;
                Some(Line::Visit(time.parse().ok()?, kind == "typed", address))
            }
            "title" => rest
                .split_once('\t')
                .map(|(address, title)| Line::Title(address, title)),
            _ => None,
        }
    }

    fn write(&self, out: &mut String) {
        match self {
            Line::Visit(time, is_typed, address) => {
                let kind = if *is_typed { "typed" } else { "visit" };
                out.push_str(&format!("{kind}\t{time}\t{address}\n"));
            }
            Line::Title(address, title) => out.push_str(&format!("title\t{address}\t{title}\n")),
        }
    }
}

type Pages = BTreeMap<String, Page>;

fn takes(all: &mut Pages, line: &Line<'_>, first: u64) {
    match line {
        Line::Visit(time, ..) if *time < first => {}
        Line::Visit(time, is_typed, address) => {
            let page = all.entry((*address).to_owned()).or_default();
            page.visits.push((*time, *is_typed));
        }
        Line::Title(address, title) => {
            if let Some(page) = all.get_mut(*address) {
                (*title).clone_into(&mut page.title);
            }
        }
    }
}

/// The pages of a text, how long that is, and whether it has much that is of no use any more. A last line without its end was cut off.
fn read(text: &str, first: u64) -> Option<(Pages, u64, bool)> {
    let whole = text.rsplit_once('\n').map_or("", |(whole, _)| whole);
    let mut lines = whole.lines();
    lines.next().filter(|line| *line == MAGIC)?;
    let (mut all, mut count, mut is_old) = (Pages::new(), 0, false);
    for line in lines {
        // So a version before said that an address was taken away, whose lines stand there yet.
        if let Some(address) = line.strip_prefix("gone\t") {
            all.remove(address);
            is_old = true;
            continue;
        }
        takes(&mut all, &Line::read(line)?, first);
        count += 1;
    }
    all.retain(|_, page| !page.visits.is_empty());
    let kept: usize = all.values().map(|page| page.visits.len() + 1).sum();
    let is_long = is_old || count > 2 * kept || text.len() > whole.len() + 1;
    Some((all, text.len() as u64, is_long))
}

impl HistoryStore {
    /// That kept at `path`, which need not exist yet.
    pub fn at(path: PathBuf, with: With<'_>, now: u64) -> HistoryStore {
        let first = now.saturating_sub(KEPT);
        let (file, found) = StoreFile::open(path, with, |text| read(text, first));
        let (all, size, is_long) = found.unwrap_or_default();
        let mut store = HistoryStore {
            file,
            all,
            size,
            most: ROOM.max(2 * size),
        };
        if is_long {
            store.writes_anew();
        }
        store
    }

    /// One that has nothing and keeps nothing.
    #[cfg(test)]
    pub fn none() -> HistoryStore {
        HistoryStore {
            file: StoreFile::nowhere(),
            all: Pages::new(),
            size: 0,
            most: 0,
        }
    }

    fn writes_anew(&mut self) {
        let mut text = format!("{MAGIC}\n");
        for (address, page) in &self.all {
            for (time, is_typed) in &page.visits {
                Line::Visit(*time, *is_typed, address).write(&mut text);
            }
            Line::Title(address, &page.title).write(&mut text);
        }
        self.size = text.len() as u64;
        self.most = ROOM.max(2 * self.size);
        self.file.is(text);
    }

    fn adds(&mut self, line: &Line<'_>) {
        takes(&mut self.all, line, 0);
        // The first line stands in a file that was written whole, and one that the disk did not take is written so again.
        if self.size == 0 || self.size > self.most || self.file.standing() == Standing::Failing {
            return self.writes_anew();
        }
        let mut text = String::new();
        line.write(&mut text);
        self.size += (text.len() + MORE) as u64;
        self.file.adds(text);
    }

    /// The person came to a page. HistoryTabHelper and CanAddURLToHistory: only what they can ask a server for once more is kept, and one that
    /// is no longer than `LONGEST_ADDRESS`.
    pub fn visits(&mut self, address: &str, is_typed: bool, now: u64) {
        let is_short = address.len() <= LONGEST_ADDRESS;
        if is_short && (address.starts_with("http://") || address.starts_with("https://")) {
            debug_assert!(!address.contains(['\t', '\n']), "a parsed URL has none");
            self.adds(&Line::Visit(now, is_typed, address));
        }
    }

    /// The page that they are at has this title.
    pub fn is_titled(&mut self, address: &str, title: &str) {
        let title: String = title
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        let title = title.trim();
        if self
            .all
            .get(address)
            .is_some_and(|page| page.title != title)
        {
            self.adds(&Line::Title(address, title));
        }
    }

    /// The person has nothing of an address kept, and the file says nothing of it any more.
    pub fn forgets(&mut self, address: &str) {
        if self.all.remove(address).is_some() {
            self.writes_anew();
        }
    }

    /// How many pages are kept that are of the site of this host.
    pub fn count_of(&self, host: &str) -> usize {
        let addresses = self.all.keys();
        addresses
            .filter(|address| site::is_at(address, host))
            .count()
    }

    /// The same for all of these.
    pub fn forgets_site(&mut self, host: &str) {
        let count = self.all.len();
        self.all.retain(|address, _| !site::is_at(address, host));
        if self.all.len() < count {
            self.writes_anew();
        }
    }

    /// Nothing of any page is kept.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        self.all.clear();
        self.size = 0;
        self.file.clears(keys);
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }

    pub fn pages(&self) -> impl Iterator<Item = (&str, &Page)> {
        self.all.iter().map(|(address, page)| (&address[..], page))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sessions::Sessions;

    #[test]
    fn a_page_has_only_so_much_kept() {
        let (mut budget, now) = (Budget::default(), Instant::now());
        assert!(budget.has_visit());
        let titled = |budget: &mut Budget, at: Duration| {
            let all = (0..10_000).filter(|_| budget.has_title(now + at));
            all.count()
        };
        assert_eq!(titled(&mut budget, Duration::ZERO), 10);
        assert_eq!((0..10_000).filter(|_| budget.has_visit()).count(), 9);
        budget.is_loaded(now);
        assert_eq!(titled(&mut budget, Duration::from_secs(5)), 0);
        assert_eq!(titled(&mut budget, Duration::from_secs(4)), 10);
        budget.acts();
        assert_eq!(titled(&mut budget, Duration::ZERO), 0);
        assert!(budget.has_visit());
        assert_eq!(titled(&mut budget, Duration::from_secs(60)), 10);
    }

    #[test]
    fn the_file_is_written_anew_while_it_grows() {
        let mut sessions = Sessions::new("history-anew");
        let mut store = sessions.next(|path, with| HistoryStore::at(path, with, 0));
        store.visits("https://a.test/", true, 5);
        store.visits(
            &format!("https://a.test/{}", "a".repeat(LONGEST_ADDRESS)),
            true,
            5,
        );
        for i in 0..2000 {
            store.is_titled("https://a.test/", &format!("{i}{}", "x".repeat(1000)));
        }
        sessions.ends();
        let size = std::fs::metadata(sessions.file()).expect("it was written");
        assert!(size.len() <= ROOM + 2000, "{size:?}");
        let again = sessions.next(|path, with| HistoryStore::at(path, with, 6));
        assert!(again.pages().eq(store.pages()));
        assert_eq!(again.pages().count(), 1);
    }

    /// The length of the file says so: a row behind the others would leave those as they were.
    #[test]
    fn what_goes_is_in_the_file_no_more() {
        let mut sessions = Sessions::new("history-goes");
        let gone = "visit\t5\thttps://b.test/\ngone\thttps://b.test/\n";
        let own = format!("{MAGIC}\nvisit\t5\thttps://a.test/\ntitle\thttps://a.test/\tone\n");
        // A version before had such a row.
        std::fs::write(sessions.file(), format!("{own}{gone}")).expect("a file");
        let goes: [fn(&mut HistoryStore); 3] = [
            |_| {},
            |store| {
                store.visits("https://b.test/", false, 5);
                store.forgets("https://b.test/");
            },
            |store| {
                store.visits("https://b.test/", false, 5);
                store.forgets_site("b.test");
            },
        ];
        for goes in goes {
            let mut store = sessions.next(|path, with| HistoryStore::at(path, with, 6));
            goes(&mut store);
            sessions.ends();
            let size = std::fs::metadata(sessions.file()).expect("it was written");
            assert_eq!(size.len(), (own.len() + MORE) as u64);
        }
    }

    #[test]
    fn what_was_visited_is_there_again() {
        let mut sessions = Sessions::new("history");
        let day = 24 * 60 * 60;
        let mut store = sessions.next(|path, with| HistoryStore::at(path, with, 0));
        store.visits("https://a.test/", true, 5);
        store.visits("https://a.test/", false, 80 * day);
        store.is_titled("https://a.test/", "one\ttwo ");
        store.visits("https://b.test/", false, 6);
        store.visits("https://c.test/", false, 81 * day);
        store.forgets("https://c.test/");
        store.clears(&Ok(Keys::of_session()));
        store.visits("https://a.test/", true, 5);
        store.visits("https://a.test/", false, 80 * day);
        store.is_titled("https://a.test/", "one\ttwo ");
        store.visits("https://b.test/", false, 6);
        store.visits("about:blank", true, 7);
        let seen = |store: &HistoryStore| {
            let of = |(address, page): (&str, &Page)| {
                format!("{address} {:?} {:?}", page.title, page.visits)
            };
            store.pages().map(of).collect::<Vec<_>>()
        };
        let a = format!(
            "https://a.test/ \"one two\" [(5, true), ({}, false)]",
            80 * day
        );
        assert_eq!(seen(&store), [&a[..], "https://b.test/ \"\" [(6, false)]"]);
        let mut at = |now| seen(&sessions.next(|path, with| HistoryStore::at(path, with, now)));
        assert_eq!(at(80 * day), seen(&store));
        // What is old goes.
        let last = format!("https://a.test/ \"one two\" [({}, false)]", 80 * day);
        for _ in 0..2 {
            assert_eq!(at(91 * day), [&last[..]]);
        }
    }

    #[test]
    fn the_open_file_of_a_version_before_is_taken_as_it_is() {
        let mut sessions = Sessions::new("history-before");
        let text = format!("{MAGIC}\nvisit\t5\thttps://a.test/\nvisit\t99");
        std::fs::write(sessions.file(), text).expect("a file");
        for _ in 0..2 {
            let mut store = sessions.next(|path, with| HistoryStore::at(path, with, 6));
            let all: Vec<_> = store.pages().map(|(address, _)| address).collect();
            assert_eq!(all, ["https://a.test/"]);
            store.visits("https://a.test/", false, 6);
        }
        sessions.ends();
        let bytes = std::fs::read(sessions.file()).expect("it was written");
        assert!(!bytes.windows(6).any(|of| of == b"a.test"));
        // The same in place of the sealed one is somebody else's.
        let text = format!("{MAGIC}\nvisit\t5\thttps://b.test/\n");
        std::fs::write(sessions.file(), text).expect("a file");
        let store = sessions.next(|path, with| HistoryStore::at(path, with, 6));
        assert_eq!(store.pages().count(), 0);
        assert_eq!(store.standing(), Standing::Unopened);
    }
}
