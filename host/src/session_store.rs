//! The tabs of the window with the addresses that each has been at, as Chromium's SessionService keeps them: so that the ones of the last
//! session are there again, by the person's key or by `--restore-last-session`. The profile has two files, that of this session and that of the
//! one before, each written over by rename.
//!
//! Residual. Not covered: the forms and the session storage of the entries. The next diff builds: both beside the state of an entry, the form with
//! the question that a reload of it asks. Absence shows as: a restored page that came of a form, and asks its server for the address alone.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAGIC: &str = "apiclient-session/1";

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
    /// Those of these entries that are kept, each its address, its title and its state, of which so many are before the current one.
    pub fn of<'a>(
        entries: impl Iterator<Item = (&'a str, &'a str, &'a [u8])>,
        current: usize,
    ) -> Tab {
        let first = current.saturating_sub(NEAR);
        let near = entries.skip(first).take(current - first + NEAR);
        let near = near.map(|(address, title, state)| {
            let mut room = LARGEST;
            let mut has = |size: usize| {
                let left = room.checked_sub(size);
                room = left.unwrap_or(room);
                left.is_some()
            };
            Entry {
                address: if has(address.len()) { address } else { "" }.to_owned(),
                title: if has(title.len()) { title } else { "" }.to_owned(),
                state: if has(state.len()) { state } else { &[] }.to_vec(),
            }
        });
        Tab {
            entries: near.collect(),
            current: current - first,
        }
    }
}

impl Window {
    fn text(&self) -> String {
        let plain = |of: &str| of.replace(|c: char| c.is_control(), " ");
        let mut text = format!("{MAGIC}\nactive\t{}\n", self.active);
        for tab in &self.tabs {
            text.push_str(&format!("tab\t{}\n", tab.current));
            for entry in &tab.entries {
                let state: String = entry.state.iter().map(|b| format!("{b:02x}")).collect();
                let (address, title) = (plain(&entry.address), plain(&entry.title));
                text.push_str(&format!("entry\t{address}\t{title}\t{state}\n"));
            }
        }
        text
    }

    fn read(text: &str) -> Option<Window> {
        let mut lines = text.lines();
        let mut window = Window::default();
        lines.next().filter(|line| *line == MAGIC)?;
        for line in lines {
            let (kind, rest) = line.split_once('\t')?;
            match kind {
                "active" => window.active = rest.parse().ok()?,
                "tab" => window.tabs.push(Tab {
                    entries: Vec::new(),
                    current: rest.parse().ok()?,
                }),
                "entry" => {
                    let [address, title, state] =
                        rest.split('\t').collect::<Vec<_>>().try_into().ok()?;
                    let bytes = state.as_bytes().chunks(2);
                    let byte =
                        |of: &[u8]| u8::from_str_radix(std::str::from_utf8(of).ok()?, 16).ok();
                    window.tabs.last_mut()?.entries.push(Entry {
                        address: address.to_owned(),
                        title: title.to_owned(),
                        state: bytes.map(byte).collect::<Option<_>>()?,
                    });
                }
                _ => return None,
            }
        }
        window.tabs.retain(|tab| tab.current < tab.entries.len());
        window.active = window.active.min(window.tabs.len().saturating_sub(1));
        (!window.tabs.is_empty()).then_some(window)
    }
}

pub struct SessionStore {
    path: PathBuf,
    last: Option<Window>,
    /// What the file has, and when it is to be written.
    written: Window,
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
            last: text.ok().and_then(|text| Window::read(&text)),
            written: Window::default(),
            due: None,
        }
    }

    /// The window of the session before, once.
    pub fn take_last(&mut self) -> Option<Window> {
        self.last.take()
    }

    /// Nothing is left of the session before.
    pub fn forgets_last(&mut self) {
        self.last = None;
        match std::fs::remove_file(self.path.with_extension("last")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                panic!("{} cannot be removed: {e}", self.path.display())
            }
            _ => {}
        }
    }

    /// Something of the window is another.
    pub fn changes(&mut self, now: Instant) {
        self.due.get_or_insert(now + LATER);
    }

    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    /// With no window that could be there again the file stays as it was.
    pub fn writes(&mut self, window: Option<Window>) {
        self.due = None;
        let Some(window) = window.filter(|of| *of != self.written) else {
            return;
        };
        let new = self.path.with_extension("new");
        std::fs::write(&new, window.text())
            .and_then(|()| std::fs::rename(&new, &self.path))
            .unwrap_or_else(|e| panic!("{} cannot be written: {e}", self.path.display()));
        self.written = window;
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
        };
        fn parts(of: &Entry) -> (&str, &str, &[u8]) {
            (&of.address, &of.title, &of.state)
        }
        let all: Vec<Entry> = (0..50).map(entry).collect();
        let tab = Tab::of(all.iter().map(parts), 20);
        assert_eq!((tab.entries.len(), tab.current), (12, 6));
        assert_eq!(tab.entries[6], entry(20));
        let last = &tab.entries[11];
        assert_eq!(
            (&last.address[..], last.state.len()),
            ("https://a.test/25", 0)
        );
        assert_eq!(Tab::of(all[..1].iter().map(parts), 0).entries, [entry(0)]);
    }

    #[test]
    fn a_window_is_there_in_the_next_session() {
        let path = std::env::temp_dir().join(format!("session-{}", std::process::id()));
        let entry = |address: &str, title: &str, state: &[u8]| Entry {
            address: address.to_owned(),
            title: title.to_owned(),
            state: state.to_vec(),
        };
        let first = Tab {
            entries: vec![
                entry("https://a.test/", "a b", &[]),
                entry("https://a.test/#b", "", &[0, 255, 16]),
            ],
            current: 1,
        };
        let window = Window {
            tabs: vec![first.clone(), first],
            active: 1,
        };
        assert_eq!(SessionStore::at(&path).take_last(), None);
        SessionStore::at(&path).writes(Some(window.clone()));
        let mut next = SessionStore::at(&path);
        assert_eq!(next.take_last(), Some(window.clone()));
        assert_eq!(next.take_last(), None);
        // One that never wrote leaves the one before it.
        assert_eq!(SessionStore::at(&path).take_last(), Some(window));
        std::fs::write(&path, "another").expect("a file");
        assert_eq!(SessionStore::at(&path).take_last(), None);
        std::fs::remove_file(path.with_extension("last")).expect("it was written");
    }
}
