//! The pages that the person visited, which the address bar proposes and the list of them shows: Chromium's HistoryBackend. The profile keeps
//! them in one file that grows by a line for each visit, and is written anew without what is of no use any more. Nothing of it leaves the machine,
//! and no renderer is told of it. How much a page may have it keep is in `Budget`.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
    path: PathBuf,
    all: BTreeMap<String, Page>,
    /// The end of the file, once something was added to it.
    file: Option<File>,
    /// How many bytes that has, and with how many it is written anew.
    size: u64,
    most: u64,
}

/// A line of the file: a visit with its time and whether the address was typed, the title of an address, or that nothing of it is kept.
enum Line<'a> {
    Visit(u64, bool, &'a str),
    Title(&'a str, &'a str),
    Gone(&'a str),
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
            "gone" => Some(Line::Gone(rest)),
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
            Line::Gone(address) => out.push_str(&format!("gone\t{address}\n")),
        }
    }
}

impl HistoryStore {
    /// That kept at `path`, a file the profile names; it need not exist yet. One that this host did not write in this format is a corrupt
    /// profile, which the host refuses to start on, but for its last line, which a crash may have cut off.
    pub fn at(path: &Path, now: u64) -> HistoryStore {
        let text = match std::fs::read(path) {
            Ok(text) => String::from_utf8_lossy(&text).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => format!("{MAGIC}\n"),
            Err(e) => panic!("{} cannot be read: {e}", path.display()),
        };
        let mut store = HistoryStore {
            path: path.to_owned(),
            all: BTreeMap::new(),
            file: None,
            size: text.len() as u64,
            most: ROOM.max(2 * text.len() as u64),
        };
        let whole = text.rsplit_once('\n').map_or("", |(whole, _)| whole);
        let mut lines = whole.lines();
        let is_own = lines.next() == Some(MAGIC);
        let first = now.saturating_sub(KEPT);
        let mut count = 0;
        for line in lines.filter(|_| is_own) {
            let line = Line::read(line);
            let line =
                line.unwrap_or_else(|| panic!("{} holds a line of no history", path.display()));
            count += 1;
            store.takes(&line, first);
        }
        assert!(is_own, "{} holds no history of this host", path.display());
        store.all.retain(|_, page| !page.visits.is_empty());
        let kept: usize = store.all.values().map(|page| page.visits.len() + 1).sum();
        // Each time a little less than half of it is of no use any more.
        if count > 2 * kept || text.len() > whole.len() + 1 {
            store.writes_anew();
        }
        store
    }

    fn takes(&mut self, line: &Line<'_>, first: u64) {
        match line {
            Line::Visit(time, ..) if *time < first => {}
            Line::Visit(time, is_typed, address) => {
                let page = self.all.entry((*address).to_owned()).or_default();
                page.visits.push((*time, *is_typed));
            }
            Line::Title(address, title) => {
                if let Some(page) = self.all.get_mut(*address) {
                    (*title).clone_into(&mut page.title);
                }
            }
            Line::Gone(address) => _ = self.all.remove(*address),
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
        let new = self.path.with_extension("new");
        std::fs::write(&new, text)
            .and_then(|()| std::fs::rename(&new, &self.path))
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", self.path.display()));
        self.file = None;
    }

    fn adds(&mut self, line: &Line<'_>) {
        self.takes(line, 0);
        if self.size > self.most {
            return self.writes_anew();
        }
        let mut text = String::new();
        if !self.path.exists() {
            text = format!("{MAGIC}\n");
        }
        line.write(&mut text);
        self.size += text.len() as u64;
        let path = &self.path;
        let file = self.file.get_or_insert_with(|| {
            let file = OpenOptions::new().append(true).create(true).open(path);
            file.unwrap_or_else(|e| panic!("{} cannot be opened: {e}", path.display()))
        });
        file.write_all(text.as_bytes())
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", path.display()));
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

    /// The person has nothing of an address kept.
    pub fn forgets(&mut self, address: &str) {
        if self.all.contains_key(address) {
            self.adds(&Line::Gone(address));
        }
    }

    /// Nothing of any page is kept.
    pub fn clears(&mut self) {
        self.all.clear();
        self.writes_anew();
    }

    pub fn pages(&self) -> impl Iterator<Item = (&str, &Page)> {
        self.all.iter().map(|(address, page)| (&address[..], page))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let path = std::env::temp_dir().join(format!("history-anew-{}", std::process::id()));
        let mut store = HistoryStore::at(&path, 0);
        store.visits("https://a.test/", true, 5);
        store.visits(
            &format!("https://a.test/{}", "a".repeat(LONGEST_ADDRESS)),
            true,
            5,
        );
        for i in 0..2000 {
            store.is_titled("https://a.test/", &format!("{i}{}", "x".repeat(1000)));
        }
        let size = std::fs::metadata(&path).expect("it was written").len();
        assert!(size <= ROOM + 2000, "{size}");
        let again = HistoryStore::at(&path, 6);
        assert!(again.pages().eq(store.pages()));
        assert_eq!(again.pages().count(), 1);
        std::fs::remove_file(&path).expect("it was written");
    }

    #[test]
    fn what_was_visited_is_there_again() {
        let path = std::env::temp_dir().join(format!("history-{}", std::process::id()));
        let day = 24 * 60 * 60;
        let mut store = HistoryStore::at(&path, 0);
        store.visits("https://a.test/", true, 5);
        store.visits("https://a.test/", false, 80 * day);
        store.is_titled("https://a.test/", "one\ttwo ");
        store.visits("https://b.test/", false, 6);
        store.visits("https://c.test/", false, 81 * day);
        store.forgets("https://c.test/");
        store.clears();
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
        assert_eq!(seen(&HistoryStore::at(&path, 80 * day)), seen(&store));
        // What is old goes, and the line that a crash cut off.
        let mut text = std::fs::read(&path).expect("it was written");
        text.extend(b"visit\t99");
        std::fs::write(&path, text).expect("the same file");
        let later = seen(&HistoryStore::at(&path, 91 * day));
        assert_eq!(
            later,
            [format!(
                "https://a.test/ \"one two\" [({}, false)]",
                80 * day
            )]
        );
        assert_eq!(seen(&HistoryStore::at(&path, 91 * day)), later);
        std::fs::remove_file(&path).expect("it was written");
    }
}
