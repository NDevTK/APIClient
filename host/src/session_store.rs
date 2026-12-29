//! The tabs of the windows with the addresses that each has been at, as Chromium's SessionService keeps them: so that the ones of the last
//! session are there again, by the person's key or by `--restore-last-session`. The profile has two files, that of this session and that of the
//! one before, each written over by rename.
//!
//! Residual. Not covered: the forms and the session storage of the entries. The next diff builds: both beside the state of an entry, the form with
//! the question that a reload of it asks. Absence shows as: a restored page that came of a form, and asks its server for the address alone.
//!
//! Residual. Not covered: where each window stood and how large it was. The next diff builds: `messages::Display` of a window beside its tabs.
//! Absence shows as: windows of the last session that stand where the system puts them.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAGIC: &str = "apiclient-session/3";

/// How many entries before the current one and from it on are kept: sessions::gMaxPersistNavigationCount.
const NEAR: usize = 6;

/// How many bytes an entry has in the file, but for the names of its line. What has no room in the order of its address, its title and its state
/// is left out whole, so a restored page finds `history.state` null: CreateUpdateTabNavigationCommand and
/// SerializedNavigationEntry::WriteToPickle.
const LARGEST: usize = 65535 - 1024;

/// How long after a change it is written: SessionService's kSaveDelay.
const LATER: Duration = Duration::from_millis(2500);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub address: String,
    pub title: String,
    /// See `navigation_controller::Entry::state`.
    pub state: Vec<u8>,
    /// Those of its place and of its document, by which entries that have the same are told from others.
    pub numbers: [u64; 2],
    /// `Site::key` of each site of `navigation_controller::Entry::way`.
    pub way: Vec<String>,
    pub frames: Vec<Frame>,
}

/// Where a frame of the page stands in an entry: `navigation_controller::Place`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub key: String,
    pub address: String,
    pub state: Vec<u8>,
    pub numbers: [u64; 2],
    pub way: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tab {
    pub entries: Vec<Entry>,
    pub current: usize,
}

/// The tabs of a window, and which of them was before the person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Window {
    pub tabs: Vec<Tab>,
    pub active: usize,
}

impl Tab {
    /// Those of these entries that are kept, of which so many are before the current one.
    pub fn of(entries: impl Iterator<Item = Entry>, current: usize) -> Tab {
        let first = current.saturating_sub(NEAR);
        let near = entries.skip(first).take(current - first + NEAR);
        let near = near.map(|mut entry| {
            let mut room = LARGEST;
            let mut has = |size: usize| {
                let left = room.checked_sub(size);
                room = left.unwrap_or(room);
                left.is_some()
            };
            for part in [&mut entry.address, &mut entry.title] {
                if !has(part.len()) {
                    part.clear();
                }
            }
            if !has(entry.state.len()) {
                entry.state.clear();
            }
            entry
                .frames
                .retain(|of| has(of.key.len() + of.address.len() + of.state.len()));
            entry
        });
        Tab {
            entries: near.collect(),
            current: current - first,
        }
    }
}

/// The text of the file with these windows.
fn written(windows: &[Window]) -> String {
    let texts: Vec<String> = windows.iter().map(Window::text).collect();
    format!("{MAGIC}\n{}", texts.concat())
}

/// The windows of such a file, or none where it is another.
fn read(text: &str) -> Vec<Window> {
    let Some(mut all) = parts(text) else {
        return Vec::new();
    };
    for window in &mut all {
        window.tabs.retain(|tab| tab.current < tab.entries.len());
        window.active = window.active.min(window.tabs.len().saturating_sub(1));
    }
    all.retain(|window| !window.tabs.is_empty());
    all
}

impl Window {
    fn text(&self) -> String {
        let plain = |of: &str| of.replace(|c: char| c.is_control(), " ");
        let mut text = format!("window\t{}\n", self.active);
        for tab in &self.tabs {
            text.push_str(&format!("tab\t{}\n", tab.current));
            let hex = |of: &[u8]| -> String { of.iter().map(|b| format!("{b:02x}")).collect() };
            for entry in &tab.entries {
                let (address, title) = (plain(&entry.address), plain(&entry.title));
                let (state, [place, document]) = (hex(&entry.state), entry.numbers);
                let by = entry.way.join(" ");
                text.push_str(&format!(
                    "entry\t{address}\t{title}\t{state}\t{place}\t{document}\t{by}\n"
                ));
                for of in &entry.frames {
                    let (key, address) = (plain(&of.key), plain(&of.address));
                    let (state, [place, document]) = (hex(&of.state), of.numbers);
                    let by = of.way.join(" ");
                    text.push_str(&format!(
                        "frame\t{key}\t{address}\t{state}\t{place}\t{document}\t{by}\n"
                    ));
                }
            }
        }
        text
    }
}

fn parts(text: &str) -> Option<Vec<Window>> {
    let mut lines = text.lines();
    let mut all: Vec<Window> = Vec::new();
    lines.next().filter(|line| *line == MAGIC)?;
    for line in lines {
        let (kind, rest) = line.split_once('\t')?;
        match kind {
            "window" => all.push(Window {
                tabs: Vec::new(),
                active: rest.parse().ok()?,
            }),
            "tab" => all.last_mut()?.tabs.push(Tab {
                entries: Vec::new(),
                current: rest.parse().ok()?,
            }),
            "entry" | "frame" => {
                let mut own: Vec<&str> = rest.split('\t').collect();
                // One of a host that did not write the way has five.
                let way = (own.len() == 6).then(|| own.pop()).flatten();
                let way = way.unwrap_or_default().split_ascii_whitespace();
                let way = way.map(str::to_owned).collect();
                let [first, second, state, place, document] = own.try_into().ok()?;
                let bytes = state.as_bytes().chunks(2);
                let byte = |of: &[u8]| u8::from_str_radix(std::str::from_utf8(of).ok()?, 16).ok();
                let state = bytes.map(byte).collect::<Option<_>>()?;
                let numbers = [place.parse().ok()?, document.parse().ok()?];
                let (first, second) = (first.to_owned(), second.to_owned());
                let tab = all.last_mut()?.tabs.last_mut()?;
                if kind == "entry" {
                    tab.entries.push(Entry {
                        address: first,
                        title: second,
                        state,
                        numbers,
                        way,
                        frames: Vec::new(),
                    });
                } else {
                    tab.entries.last_mut()?.frames.push(Frame {
                        key: first,
                        address: second,
                        state,
                        numbers,
                        way,
                    });
                }
            }
            _ => return None,
        }
    }
    Some(all)
}

pub struct SessionStore {
    path: PathBuf,
    last: Vec<Window>,
    /// What the file has, and when it is to be written.
    written: Vec<Window>,
    due: Option<Instant>,
}

impl SessionStore {
    /// The file of this session at `path`, which the profile names, and that of the one before beside it. What this host did not write says
    /// nothing of a session.
    pub fn at(path: &Path) -> SessionStore {
        let last = path.with_extension("last");
        match std::fs::rename(path, &last) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                panic!("{} cannot be kept: {e}", path.display())
            }
            _ => {}
        }
        let text = std::fs::read_to_string(&last);
        SessionStore {
            path: path.to_owned(),
            last: text.map_or(Vec::new(), |text| read(&text)),
            written: Vec::new(),
            due: None,
        }
    }

    /// The windows of the session before, once.
    pub fn take_last(&mut self) -> Vec<Window> {
        std::mem::take(&mut self.last)
    }

    /// Nothing is left of the session before.
    pub fn forgets_last(&mut self) {
        self.last = Vec::new();
        match std::fs::remove_file(self.path.with_extension("last")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                panic!("{} cannot be removed: {e}", self.path.display())
            }
            _ => {}
        }
    }

    /// Something of a window is another.
    pub fn changes(&mut self, now: Instant) {
        self.due.get_or_insert(now + LATER);
    }

    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    /// With no window that could be there again the file stays as it was.
    pub fn writes(&mut self, windows: Option<Vec<Window>>) {
        self.due = None;
        let Some(windows) = windows.filter(|of| *of != self.written) else {
            return;
        };
        let new = self.path.with_extension("new");
        std::fs::write(&new, written(&windows))
            .and_then(|()| std::fs::rename(&new, &self.path))
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", self.path.display()));
        self.written = windows;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_has_only_so_much_kept() {
        let entry = |at: usize| Entry {
            address: format!("https://a.test/{at}"),
            title: String::new(),
            state: vec![0; if at == 25 { LARGEST } else { 100 }],
            ..Entry::default()
        };
        let all: Vec<Entry> = (0..50).map(entry).collect();
        let tab = Tab::of(all.iter().cloned(), 20);
        assert_eq!((tab.entries.len(), tab.current), (12, 6));
        assert_eq!(tab.entries[6], entry(20));
        let last = &tab.entries[11];
        assert_eq!(
            (&last.address[..], last.state.len()),
            ("https://a.test/25", 0)
        );
        assert_eq!(Tab::of(all[..1].iter().cloned(), 0).entries, [entry(0)]);
    }

    #[test]
    fn the_windows_are_there_in_the_next_session() {
        let path = std::env::temp_dir().join(format!("session-{}", std::process::id()));
        let entry = |address: &str, title: &str, state: &[u8]| Entry {
            address: address.to_owned(),
            title: title.to_owned(),
            state: state.to_vec(),
            numbers: [3, 7],
            way: title
                .split_ascii_whitespace()
                .map(|of| format!("https://{of}"))
                .collect(),
            frames: vec![Frame {
                key: "=a/0".to_owned(),
                address: "https://b.test/".to_owned(),
                state: vec![1, 2],
                numbers: [4, u64::MAX],
                way: vec!["program:".to_owned()],
            }],
        };
        let first = Tab {
            entries: vec![
                entry("https://a.test/", "a b", &[]),
                entry("https://a.test/#b", "", &[0, 255, 16]),
            ],
            current: 1,
        };
        let window = |tabs: Vec<Tab>, active| Window { tabs, active };
        let all = vec![
            window(vec![first.clone(), first.clone()], 1),
            window(vec![first], 0),
        ];
        assert_eq!(SessionStore::at(&path).take_last(), []);
        SessionStore::at(&path).writes(Some(all.clone()));
        let mut next = SessionStore::at(&path);
        assert_eq!(next.take_last(), all);
        assert_eq!(next.take_last(), []);
        // One that never wrote leaves the one before it.
        assert_eq!(SessionStore::at(&path).take_last(), all);
        std::fs::write(&path, "another").expect("a file");
        assert_eq!(SessionStore::at(&path).take_last(), []);
        std::fs::remove_file(path.with_extension("last")).expect("it was written");
    }
}
