//! The local storage of all sites (HTML §12.2.3 The localStorage getter) in the profile. Each storage key has a file named by a number, which begins with
//! the key and goes on with what became of its items. A page finds its items as it opens, which are read then; what pages write is handed to a thread
//! that has the files, some seconds behind them, so that no page and no frame of the window waits for the disk.
//!
//! The files are not sealed, as Chrome's are not. Residual. Not covered: a site that the person locks with a password, whose file is to be a block like that
//! of its cookies (messages/src/sealed.rs), and whose name is to stand in none. The next diff builds: that of the locked sites, by the cookie process.
//! Absence shows as: the login of a site that keeps it here can be read by who has the profile.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use apiclient_messages::visit::{Item, Written};
use apiclient_messages::{Field, List, Piece, Str};
use apiclient_net_stack::json_object;

use crate::web_storage::StorageAreas;

const MAGIC: &str = "apiclient-local-storage/1 ";

/// `kCommitDefaultDelaySecs` of Chromium's async_dom_storage_database.
const WRITES: Duration = Duration::from_secs(5);

/// A file is written anew once it is so much longer than twice its items.
const SLACK: u64 = 64 * 1024;

/// What a storage key has in its file.
struct Kept {
    number: u32,
    /// The length of the file.
    bytes: u64,
    /// In seconds since 1970.
    used: u64,
    is_read: bool,
    /// The file is to be written anew, as something in it cannot be read or was not written.
    is_broken: bool,
}

/// What a page wrote that the file has not.
#[derive(Default)]
struct Changed {
    /// All went first.
    all: bool,
    keys: BTreeSet<String>,
}

enum Job {
    Appends(u32, Vec<u8>),
    /// The file is this from now on.
    Is(u32, Vec<u8>),
    /// A page has read it now.
    Used(u32),
    Goes(u32),
}

pub struct LocalStorage {
    areas: StorageAreas,
    dir: PathBuf,
    /// What stands in the directory, until it was asked for.
    found: Option<Receiver<BTreeMap<String, Kept>>>,
    kept: BTreeMap<String, Kept>,
    last: u32,
    changed: BTreeMap<String, Changed>,
    writes_at: Option<Instant>,
    /// None once the session is over.
    jobs: Option<Sender<Job>>,
    failed: Receiver<u32>,
    thread: Option<JoinHandle<()>>,
}

fn now() -> u64 {
    seconds(SystemTime::now())
}

fn seconds(of: SystemTime) -> u64 {
    of.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn says(what: &str, why: &std::io::Error) {
    eprintln!(
        "[host] @LOCALSTORAGE {}",
        json_object!("what": what, "why": why.to_string())
    );
}

/// The first line of a file, without which it is none of ours.
fn head(key: &str) -> Vec<u8> {
    format!("{MAGIC}{key}\n").into_bytes()
}

/// An entry as it stands in a file: its length and its bytes. None for one that no page of ours wrote, as it is too long.
fn entry(key: Option<&str>, value: Option<&str>) -> Option<Vec<u8>> {
    let text = |of: Option<&str>| match of {
        Some(of) => Str::new(of).map(Some),
        None => Some(None),
    };
    let written = Written {
        key: text(key)?,
        value: text(value)?,
    };
    let mut bytes = vec![0; 4];
    written.write(&mut bytes);
    let length = u32::try_from(bytes.len() - 4).ok()?;
    bytes[..4].copy_from_slice(&length.to_le_bytes());
    Some(bytes)
}

/// The keys of the files in the directory. What is no file of ours stays where it is.
fn finds(dir: &Path) -> BTreeMap<String, Kept> {
    let mut kept = BTreeMap::new();
    for of in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Some(number) = of.file_name().to_str().and_then(|name| name.parse().ok()) else {
            continue;
        };
        let Ok(about) = of.metadata() else {
            continue;
        };
        let mut first = Vec::new();
        let read = File::open(of.path()).and_then(|file| file.take(8192).read_to_end(&mut first));
        let line = first.split(|of| *of == b'\n').next().unwrap_or_default();
        let key = std::str::from_utf8(line).ok();
        let key = key.and_then(|line| line.strip_prefix(MAGIC));
        if let (Ok(_), Some(key)) = (read, key) {
            let own = Kept {
                number,
                bytes: about.len(),
                used: about.modified().map_or(0, seconds),
                is_read: false,
                is_broken: false,
            };
            kept.insert(key.to_owned(), own);
        }
    }
    kept
}

fn does(dir: &Path, job: Job) -> Result<(), (u32, std::io::Error)> {
    let at = |number: u32| dir.join(number.to_string());
    let (number, done) = match job {
        Job::Appends(number, bytes) => {
            let file = File::options().append(true).open(at(number));
            (number, file.and_then(|mut file| file.write_all(&bytes)))
        }
        Job::Is(number, bytes) => {
            let new = dir.join("new");
            let made = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&new, bytes));
            (
                number,
                made.and_then(|()| std::fs::rename(&new, at(number))),
            )
        }
        Job::Used(number) => {
            let file = File::options().append(true).open(at(number));
            // When it was used is of no weight where the system does not take it.
            let _ = file.and_then(|file| file.set_modified(SystemTime::now()));
            return Ok(());
        }
        Job::Goes(number) => match std::fs::remove_file(at(number)) {
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            gone => (number, gone),
        },
    };
    done.map_err(|why| (number, why))
}

impl LocalStorage {
    /// That of the directory `dir`, which need not exist yet.
    pub fn at(dir: PathBuf) -> LocalStorage {
        let (jobs, asked) = channel();
        let (fails, failed) = channel();
        let (tells, found) = channel();
        let own = dir.clone();
        let run = move || {
            // The session may have ended before it asked for any.
            let _ = tells.send(finds(&own));
            for job in asked {
                if let Err((number, why)) = does(&own, job) {
                    says("what a site keeps", &why);
                    let _ = fails.send(number);
                }
            }
        };
        let thread = std::thread::Builder::new().name("local storage".to_owned());
        let thread = thread.spawn(run).expect("the OS refused a thread");
        LocalStorage {
            areas: StorageAreas::default(),
            dir,
            found: Some(found),
            kept: BTreeMap::new(),
            last: 0,
            changed: BTreeMap::new(),
            writes_at: None,
            jobs: Some(jobs),
            failed,
            thread: Some(thread),
        }
    }

    fn says(&self, job: Job) {
        let jobs = self.jobs.as_ref().expect("the session goes on");
        jobs.send(job).expect("the thread ends behind the session");
    }

    fn known(&mut self) -> &mut BTreeMap<String, Kept> {
        if let Some(found) = self.found.take() {
            self.kept = found.recv().unwrap_or_default();
            let last = self.kept.values().map(|of| of.number).max();
            self.last = last.unwrap_or_default();
        }
        &mut self.kept
    }

    /// The items of a key are in memory from now on.
    fn reads(&mut self, key: &str) {
        let dir = self.dir.clone();
        let Some(kept) = self.known().get_mut(key).filter(|of| !of.is_read) else {
            return;
        };
        (kept.is_read, kept.used) = (true, now());
        let number = kept.number;
        let bytes = std::fs::read(dir.join(number.to_string()));
        let bytes = bytes.unwrap_or_else(|why| {
            says("the items of a site", &why);
            // What a page writes from now on is all that the file has.
            kept.is_broken = true;
            Vec::new()
        });
        let mut rest = bytes.get(head(key).len()..).unwrap_or_default();
        while let Some((length, behind)) = rest.split_first_chunk() {
            let length = u32::from_le_bytes(*length) as usize;
            let Some((one, behind)) = behind.split_at_checked(length) else {
                break;
            };
            let Ok(written) = Piece::whole::<Written>(one) else {
                break;
            };
            let item = (written.key.as_deref(), written.value.as_deref());
            self.areas.stored(key, item);
            rest = behind;
        }
        // The browser ended while it wrote, or the disk was full.
        if !rest.is_empty() {
            self.kept.get_mut(key).expect("just seen").is_broken = true;
            self.changed.entry(key.to_owned()).or_default();
            self.writes_soon();
        }
        self.says(Job::Used(number));
    }

    /// See `StorageAreas::items`.
    pub fn items(&mut self, key: &str) -> List<Item, { 1 << 20 }> {
        self.reads(key);
        self.areas.items(key)
    }

    /// See `StorageAreas::stored`.
    pub fn stored(&mut self, key: &str, (item, value): (Option<&str>, Option<&str>)) {
        self.reads(key);
        // The key of one within a page of no address is a number of this session.
        let is_kept = !key.contains("^opaque:");
        if !self.areas.stored(key, (item, value)) || !is_kept {
            return;
        }
        let changed = self.changed.entry(key.to_owned()).or_default();
        match item {
            Some(item) => {
                changed.keys.insert(item.to_owned());
            }
            None => (changed.all, changed.keys) = (true, BTreeSet::new()),
        }
        self.writes_soon();
    }

    fn writes_soon(&mut self) {
        let at = Instant::now() + WRITES;
        self.writes_at.get_or_insert(at);
    }

    /// Hands over what is due, and says when the next is.
    pub fn settles(&mut self) -> Option<Instant> {
        if self.writes_at.is_some_and(|at| at <= Instant::now()) {
            self.writes();
        }
        self.writes_at
    }

    fn writes(&mut self) {
        self.writes_at = None;
        for number in self.failed.try_iter() {
            let kept = self.kept.iter_mut().find(|(_, of)| of.number == number);
            if let Some((key, kept)) = kept {
                kept.is_broken = true;
                self.changed.entry(key.clone()).or_default();
            }
        }
        for (key, changed) in std::mem::take(&mut self.changed) {
            self.writes_one(&key, &changed);
        }
    }

    fn writes_one(&mut self, key: &str, changed: &Changed) {
        let live = |(item, value): (&str, &str)| (item.len() + value.len()) as u64;
        let live: u64 = self.areas.each(key).map(live).sum();
        let kept = self.kept.get(key);
        if live == 0 && self.areas.each(key).next().is_none() {
            if let Some(kept) = self.kept.remove(key) {
                self.says(Job::Goes(kept.number));
            }
            return;
        }
        let mut more = Vec::new();
        if let Some(kept) = kept.filter(|of| !of.is_broken && !changed.all) {
            for item in &changed.keys {
                let value = self.areas.item(key, item);
                more.extend(entry(Some(item), value).unwrap_or_default());
            }
            let bytes = kept.bytes + more.len() as u64;
            if bytes <= 2 * live + SLACK {
                let number = kept.number;
                self.says(Job::Appends(number, more));
                self.kept.get_mut(key).expect("just seen").bytes = bytes;
                return;
            }
        }
        let number = kept.map(|of| of.number).unwrap_or_else(|| {
            self.last += 1;
            self.last
        });
        let mut whole = head(key);
        for (item, value) in self.areas.each(key) {
            whole.extend(entry(Some(item), Some(value)).unwrap_or_default());
        }
        let own = Kept {
            number,
            bytes: whole.len() as u64,
            used: now(),
            is_read: true,
            is_broken: false,
        };
        self.kept.insert(key.to_owned(), own);
        self.says(Job::Is(number, whole));
    }

    /// Each storage key that has items, with how many bytes they take on the disk and when a page had them last.
    pub fn sites(&mut self) -> impl Iterator<Item = (&str, u64, u64)> {
        self.known();
        self.writes();
        let kept = self.kept.iter();
        kept.map(|(key, of)| (&key[..], of.bytes, of.used))
    }

    /// The items of a key are gone.
    pub fn removes(&mut self, key: &str) {
        self.known();
        self.areas.stored(key, (None, None));
        self.changed.remove(key);
        if let Some(kept) = self.kept.remove(key) {
            self.says(Job::Goes(kept.number));
        }
    }

    /// The session is over: all is on the disk behind this.
    pub fn ends(&mut self) {
        if self.jobs.is_some() {
            self.known();
            self.writes();
        }
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for LocalStorage {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let dir = format!("local-storage-{}-{name}", std::process::id());
            let dir = std::env::temp_dir().join(dir);
            let _ = std::fs::remove_dir_all(&dir);
            Dir(dir)
        }

        /// What a session does, and what the next one finds of the key.
        fn session(&self, does: impl FnOnce(&mut LocalStorage)) {
            let mut storage = LocalStorage::at(self.0.clone());
            does(&mut storage);
            storage.ends();
        }

        fn finds(&self, key: &str) -> Vec<(String, String)> {
            let mut storage = LocalStorage::at(self.0.clone());
            let items = storage.items(key);
            let text = |of: &Item| (of.key.to_string(), of.value.to_string());
            items.iter().map(text).collect()
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
        let own = |(key, value): &(&str, &str)| (key.to_string(), value.to_string());
        of.iter().map(own).collect()
    }

    const A: &str = "https://a.test";

    #[test]
    fn the_next_session_has_what_the_last_one_left() {
        let dir = Dir::new("next");
        dir.session(|of| {
            of.stored(A, (Some("k"), Some("1")));
            of.stored(A, (Some("gone"), Some("2")));
            of.stored("https://b.test^https://c.test", (Some("k"), Some("3")));
            of.stored("https://b.test^opaque:7", (Some("k"), Some("4")));
        });
        dir.session(|of| {
            // Before any page has read it.
            of.stored(A, (Some("gone"), None));
            of.stored(A, (Some("line\nend"), Some("\0")));
        });
        assert_eq!(dir.finds(A), pairs(&[("k", "1"), ("line\nend", "\0")]));
        let within = dir.finds("https://b.test^https://c.test");
        assert_eq!(within, pairs(&[("k", "3")]));
        assert_eq!(dir.finds("https://b.test^opaque:7"), []);
        dir.session(|of| of.stored(A, (None, None)));
        assert_eq!(dir.finds(A), []);
        dir.session(|of| {
            let all: Vec<_> = of.sites().map(|(key, ..)| key.to_owned()).collect();
            assert_eq!(all, ["https://b.test^https://c.test"]);
            of.removes("https://b.test^https://c.test");
        });
        let left = std::fs::read_dir(&dir.0).expect("it is there").count();
        assert_eq!(left, 0);
    }

    /// Behind a write that did not come to its end, what stood before is there, and what comes after.
    #[test]
    fn a_file_with_a_broken_end_is_read_up_to_it_and_written_anew() {
        let dir = Dir::new("broken");
        dir.session(|of| of.stored(A, (Some("k"), Some("1"))));
        let file = dir.0.join("1");
        let mut bytes = std::fs::read(&file).expect("it is there");
        let whole = bytes.len();
        bytes.extend([9, 0, 0, 0, 1, 2]);
        std::fs::write(&file, &bytes).expect("it is ours");
        dir.session(|of| {
            assert_eq!(of.items(A).len(), 1);
            of.stored(A, (Some("l"), Some("2")));
        });
        assert_eq!(dir.finds(A), pairs(&[("k", "1"), ("l", "2")]));
        for cut in 0..whole {
            std::fs::write(&file, &bytes[..cut]).expect("it is ours");
            assert_eq!(dir.finds(A), [], "at {cut}");
        }
    }

    /// The file of an item that is written again and again stays within its bound.
    #[test]
    fn a_file_does_not_grow_with_what_is_written_over() {
        let dir = Dir::new("grows");
        dir.session(|of| {
            for at in 0..200 {
                of.stored(A, (Some("k"), Some(&format!("{at}{}", "x".repeat(1000)))));
                of.writes();
            }
        });
        let length = std::fs::metadata(dir.0.join("1"))
            .expect("it is there")
            .len();
        assert!(length <= SLACK + 2 * 1010, "{length}");
        assert!(dir.finds(A)[0].1.starts_with("199x"));
    }
}
