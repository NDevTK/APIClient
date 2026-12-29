//! The local storage of all sites (HTML §12.2.3 The localStorage getter) in the profile, sealed (local_storage/files.rs). A page finds its items as it
//! opens, and waits for them where the disk has not given them yet; what pages write is handed over some seconds behind them. So no frame of the window
//! waits for the disk.
//!
//! Residual. Not covered: a page is not there before its items are, though it may never ask for them. The next diff builds: items that the renderer asks
//! for as a script first does. Absence shows as: a disk that does not answer keeps the pages from opening.

mod files;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use apiclient_messages::List;
use apiclient_messages::visit::Item;
use apiclient_sandbox::os_crypt::{NoKey, StoreKey};
use apiclient_sandbox::pump::Waker;

use apiclient_seal::Lock;

use crate::site_data_page::is_of;
use crate::web_storage::StorageAreas;
use files::{Files, Found, Job, Said, item, seconds};

/// The name of this store among those of the profile, by which its key is drawn.
pub const STORE: &str = "local storage";

/// `kCommitDefaultDelaySecs` of Chromium's async_dom_storage_database.
const WRITES: Duration = Duration::from_secs(5);

/// A file is written anew once it is so much longer than twice its items.
const SLACK: u64 = 64 * 1024;

/// How far the items of a file are in memory.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Items {
    Unread,
    Asked,
    Here,
    /// They are behind a lock, or the disk does not give them: the file stays as it is, and what pages write is gone with the session.
    Locked,
}

/// What a storage key has in its file.
struct Kept {
    number: u32,
    /// The length of the file.
    bytes: u64,
    /// In seconds since 1970.
    used: u64,
    items: Items,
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

type IsIts = Box<dyn Fn(&str) -> bool>;

pub struct LocalStorage {
    areas: StorageAreas,
    dir: PathBuf,
    session: Waker,
    /// The thread has not said yet what stands in the directory. Beside it what the person removed meanwhile.
    is_found: bool,
    gone: Vec<IsIts>,
    has_unopened: bool,
    kept: BTreeMap<String, Kept>,
    last: u32,
    /// The sites that were opened by the person's password, and of which the thread has not said yet what is there now.
    opening: Vec<String>,
    changed: BTreeMap<String, Changed>,
    writes_at: Option<Instant>,
    /// None where nothing is kept, and once the session is over.
    thread: Option<Thread>,
}

struct Thread {
    jobs: Sender<Job>,
    said: Receiver<Said>,
    thread: JoinHandle<()>,
}

fn now() -> u64 {
    seconds(SystemTime::now())
}

/// Whether something stands in this directory.
fn has_files(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut all| all.next().is_some())
}

impl Thread {
    /// `is_anew`: all that stands there goes first.
    fn start(dir: &Path, key: StoreKey, is_anew: bool, session: Waker) -> Thread {
        let (jobs, asked) = channel();
        let (says, said) = channel();
        let mut files = Files::of(dir.to_owned(), key);
        let run = move || {
            if is_anew {
                files.goes_all();
            }
            // The session may have ended before it asked for any.
            let _ = says.send(files.finds());
            session.wake();
            for job in asked {
                if let Some(of) = files.does(job) {
                    let _ = says.send(of);
                    session.wake();
                }
            }
        };
        let thread = std::thread::Builder::new().name("local storage".to_owned());
        let thread = thread.spawn(run).expect("the OS refused a thread");
        Thread { jobs, said, thread }
    }
}

impl LocalStorage {
    /// That of the directory `dir`, which need not exist yet. Without a key nothing of it is read and nothing is kept, and what stands there stays.
    pub fn at(dir: PathBuf, key: Result<StoreKey, NoKey>, session: Waker) -> LocalStorage {
        let has_unopened = key.is_err() && has_files(&dir);
        let thread = key
            .ok()
            .map(|key| Thread::start(&dir, key, false, session.clone()));
        LocalStorage {
            areas: StorageAreas::default(),
            session,
            is_found: thread.is_none(),
            gone: Vec::new(),
            has_unopened,
            kept: BTreeMap::new(),
            last: 0,
            opening: Vec::new(),
            changed: BTreeMap::new(),
            writes_at: None,
            thread,
            dir,
        }
    }

    fn says(&self, job: Job) {
        if let Some(thread) = &self.thread {
            thread
                .jobs
                .send(job)
                .expect("the thread ends behind the session");
        }
    }

    /// Takes what the thread said.
    fn hears(&mut self) {
        while let Some(said) = self.thread.as_ref().and_then(|of| of.said.try_recv().ok()) {
            self.takes(said);
        }
    }

    fn takes(&mut self, said: Said) {
        match said {
            Said::Found(all, last, has_others) => {
                self.is_found = true;
                (self.last, self.has_unopened) = (last, has_others);
                let kept = |found: Found| Kept {
                    number: found.number,
                    bytes: found.bytes,
                    used: found.used,
                    items: if found.is_locked {
                        Items::Locked
                    } else {
                        Items::Unread
                    },
                    is_broken: found.is_old,
                };
                self.kept = all.into_iter().map(|(key, of)| (key, kept(of))).collect();
                for is_its in std::mem::take(&mut self.gone) {
                    self.removes(is_its);
                }
            }
            Said::Read(key, read) => {
                // The person may have removed it meanwhile.
                let kept = self.kept.get_mut(&key);
                let Some(kept) = kept.filter(|kept| kept.items == Items::Asked) else {
                    return;
                };
                let Some((items, is_broken)) = read else {
                    // The disk did not give it, and may another time.
                    kept.items = Items::Locked;
                    return;
                };
                kept.items = Items::Here;
                kept.is_broken |= is_broken;
                if kept.is_broken {
                    self.changed.entry(key.clone()).or_default();
                    self.writes_soon();
                }
                for (item, value) in items {
                    self.areas.stored(&key, (item.as_deref(), value.as_deref()));
                }
            }
            Said::Opened(site, numbers) => {
                self.opening.retain(|of| *of != site);
                for kept in self.kept.values_mut() {
                    if kept.items == Items::Locked && numbers.contains(&kept.number) {
                        kept.items = Items::Unread;
                    }
                }
            }
            Said::Failed(number) => {
                let kept = self.kept.iter_mut().find(|(_, of)| of.number == number);
                if let Some((key, kept)) = kept {
                    kept.is_broken = true;
                    self.changed.entry(key.clone()).or_default();
                    self.writes_soon();
                }
            }
        }
    }

    /// Takes the next word of the thread, which it waits for. Whether there is one.
    fn waits(&mut self) -> bool {
        let said = self.thread.as_ref().and_then(|of| of.said.recv().ok());
        said.map(|said| self.takes(said)).is_some()
    }

    /// Whether the items of this key are in memory. Where they are not they are asked for, and the session wakes as they come.
    pub fn has(&mut self, key: &str) -> bool {
        self.hears();
        let mut opening = self.opening.iter();
        if !self.is_found || opening.any(|site| is_of(key, Some(site))) {
            return false;
        }
        let Some(kept) = self.kept.get_mut(key) else {
            return true;
        };
        if kept.items == Items::Unread {
            (kept.items, kept.used) = (Items::Asked, now());
            let number = kept.number;
            self.says(Job::Reads(key.to_owned(), number));
            return false;
        }
        kept.items != Items::Asked
    }

    /// The lock of a site stands so from now on. What its pages wrote is in the files before one closes, and out of this memory then.
    pub fn locks(&mut self, site: &str, lock: Lock) {
        while !self.is_found && self.waits() {}
        self.writes();
        match lock {
            Lock::Opens(_) | Lock::Goes => self.opening.push(site.to_owned()),
            Lock::Closes => {
                self.opening.retain(|of| of != site);
                for (key, kept) in &mut self.kept {
                    if is_of(key, Some(site)) {
                        kept.items = Items::Locked;
                        self.areas.stored(key, (None, None));
                    }
                }
            }
        }
        if self.thread.is_none() {
            return self.opening.clear();
        }
        // Once it is behind no password any more, the files say so before this is over.
        let is_free = matches!(lock, Lock::Goes);
        self.says(Job::Locks(site.to_owned(), lock));
        let is_told = |own: &Self| !own.opening.iter().any(|of| of == site);
        while is_free && !is_told(self) && self.waits() {}
    }

    /// See `StorageAreas::items`, of a key that `has` was asked for.
    pub fn items(&self, key: &str) -> List<Item, { 1 << 20 }> {
        self.areas.items(key)
    }

    /// See `StorageAreas::stored`, by a page that found the items as it opened.
    pub fn stored(&mut self, key: &str, (item, value): (Option<&str>, Option<&str>)) {
        // The key of one within a page of no address is a number of this session.
        let is_kept = !key.contains("^opaque:") && self.thread.is_some();
        let items = self.kept.get(key).map(|of| of.items);
        let is_kept = is_kept && items.is_none_or(|of| of == Items::Here);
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
        self.hears();
        if self.writes_at.is_some_and(|at| at <= Instant::now()) {
            self.writes();
        }
        self.writes_at
    }

    fn writes(&mut self) {
        if !self.is_found {
            // Which numbers are taken is not known yet.
            return self.writes_at = Some(Instant::now() + WRITES);
        }
        self.writes_at = None;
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
            for own in &changed.keys {
                let value = self.areas.item(key, own);
                more.extend(item(Some(own), value).unwrap_or_default());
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
        let mut whole = Vec::new();
        for (own, value) in self.areas.each(key) {
            whole.extend(item(Some(own), Some(value)).unwrap_or_default());
        }
        let own = Kept {
            number,
            bytes: whole.len() as u64,
            used: now(),
            items: Items::Here,
            is_broken: false,
        };
        self.kept.insert(key.to_owned(), own);
        self.says(Job::Is(number, key.to_owned(), whole));
    }

    /// Whether the disk said by now what stands there.
    pub fn is_known(&mut self) -> bool {
        self.hears();
        self.is_found
    }

    /// Each storage key that has items, with how many bytes they take on the disk and when a page had them last, once that `is_known`.
    pub fn sites(&mut self) -> impl Iterator<Item = (&str, u64, u64)> {
        self.writes();
        let kept = self.kept.iter();
        kept.map(|(key, of)| (&key[..], of.bytes, of.used))
    }

    /// Whether there are files that could not be opened, of which no list says what they have.
    pub fn has_unopened(&self) -> bool {
        self.has_unopened
    }

    /// The items are gone of each key of which this is true.
    pub fn removes(&mut self, is_its: impl Fn(&str) -> bool + 'static) {
        if !self.is_found {
            self.gone.push(Box::new(is_its));
            return;
        }
        let keys = self.kept.keys().chain(self.changed.keys());
        let keys: BTreeSet<String> = keys.filter(|key| is_its(key)).cloned().collect();
        for key in keys {
            self.areas.stored(&key, (None, None));
            self.changed.remove(&key);
            if let Some(kept) = self.kept.remove(&key) {
                self.says(Job::Goes(kept.number));
            }
        }
    }

    /// All is gone, also what could not be opened, and what comes is kept by this key, or not at all.
    pub fn begins_anew(&mut self, key: Result<StoreKey, NoKey>) {
        self.areas = StorageAreas::default();
        self.kept.clear();
        self.changed.clear();
        self.gone.clear();
        (self.writes_at, self.has_unopened) = (None, false);
        // What the thread says of before is heard no more.
        self.stops();
        let is_kept = key.is_ok();
        let key = key.unwrap_or_else(|_| StoreKey::of_session());
        let thread = Thread::start(&self.dir, key, true, self.session.clone());
        self.thread = Some(thread);
        self.is_found = !is_kept;
        if !is_kept {
            self.stops();
            self.has_unopened = has_files(&self.dir);
        }
    }

    fn stops(&mut self) {
        if let Some(Thread { jobs, said, thread }) = self.thread.take() {
            drop((jobs, said));
            let _ = thread.join();
        }
    }

    /// The session is over: all is on the disk behind this.
    pub fn ends(&mut self) {
        while !self.is_found && self.waits() {}
        self.writes();
        self.stops();
    }
}

impl Drop for LocalStorage {
    fn drop(&mut self) {
        self.stops();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use apiclient_sandbox::os_crypt::{Keeper, Key};
    use apiclient_sandbox::pump::Pump;
    use apiclient_sandbox::secret::Secret;

    struct Dir(PathBuf);

    fn key(of: u8) -> StoreKey {
        let secret = |of: u8| Secret::of(&mut Key::from([of; 32]));
        StoreKey {
            key: secret(of),
            keeper: Keeper::File,
            before: Some(secret(of - 1)),
        }
    }

    impl LocalStorage {
        /// The items as a page that opens finds them.
        fn found(&mut self, key: &str) -> List<Item, { 1 << 20 }> {
            while !self.has(key) {
                assert!(self.waits(), "the thread goes on");
            }
            self.items(key)
        }

        /// A page that opened writes.
        fn puts(&mut self, key: &str, item: (Option<&str>, Option<&str>)) {
            self.found(key);
            self.stored(key, item);
        }
    }

    impl Dir {
        fn new(name: &str) -> Dir {
            let dir = format!("local-storage-{}-{name}", std::process::id());
            let dir = std::env::temp_dir().join(dir);
            let _ = std::fs::remove_dir_all(&dir);
            Dir(dir)
        }

        fn storage(&self, key: Result<StoreKey, NoKey>) -> LocalStorage {
            LocalStorage::at(self.0.clone(), key, Pump::new().waker())
        }

        /// What a session does, and what the next one finds of the key.
        fn session(&self, does: impl FnOnce(&mut LocalStorage)) {
            let mut storage = self.storage(Ok(key(2)));
            does(&mut storage);
            storage.ends();
        }

        fn finds(&self, key: &str) -> Vec<(String, String)> {
            let mut storage = self.storage(Ok(super::tests::key(2)));
            let items = storage.found(key);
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
            of.puts(A, (Some("k"), Some("1")));
            of.puts(A, (Some("gone"), Some("2")));
            of.puts("https://b.test^https://c.test", (Some("k"), Some("3")));
            of.puts("https://b.test^opaque:7", (Some("k"), Some("4")));
        });
        dir.session(|of| {
            of.puts(A, (Some("gone"), None));
            of.puts(A, (Some("line\nend"), Some("\0")));
        });
        assert_eq!(dir.finds(A), pairs(&[("k", "1"), ("line\nend", "\0")]));
        let within = dir.finds("https://b.test^https://c.test");
        assert_eq!(within, pairs(&[("k", "3")]));
        assert_eq!(dir.finds("https://b.test^opaque:7"), []);
        dir.session(|of| of.puts(A, (None, None)));
        assert_eq!(dir.finds(A), []);
        dir.session(|of| {
            of.found("https://b.test^https://c.test");
            let sites = of.sites();
            let all: Vec<_> = sites.map(|(key, ..)| key.to_owned()).collect();
            assert_eq!(all, ["https://b.test^https://c.test"]);
            of.removes(|key| key == "https://b.test^https://c.test");
        });
        let left = std::fs::read_dir(&dir.0).expect("it is there").count();
        assert_eq!(left, 0);
    }

    /// Behind a write that did not come to its end, what stood before is there, and what comes after.
    #[test]
    fn a_file_with_a_broken_end_is_read_up_to_it_and_written_anew() {
        let dir = Dir::new("broken");
        dir.session(|of| of.puts(A, (Some("k"), Some("1"))));
        let file = dir.0.join("1");
        let mut bytes = std::fs::read(&file).expect("it is there");
        bytes.extend([9, 0, 0, 0, 1, 2]);
        std::fs::write(&file, &bytes).expect("it is ours");
        dir.session(|of| {
            assert_eq!(of.found(A).len(), 1);
            of.puts(A, (Some("l"), Some("2")));
        });
        assert_eq!(dir.finds(A), pairs(&[("k", "1"), ("l", "2")]));
    }

    /// Nothing of a site or of what it keeps can be read there, and each other byte leaves nothing or what stood before it.
    #[test]
    fn who_has_the_files_has_nothing() {
        let dir = Dir::new("sealed");
        dir.session(|of| of.puts(A, (Some("token"), Some("secret"))));
        let file = dir.0.join("1");
        let bytes = std::fs::read(&file).expect("it is there");
        for word in ["a.test", "token", "secret"] {
            let is_there = bytes.windows(word.len()).any(|of| of == word.as_bytes());
            assert!(!is_there, "{word}");
        }
        for at in 0..bytes.len() {
            let mut other = bytes.clone();
            other[at] ^= 1;
            std::fs::write(&file, &other).expect("it is ours");
            assert_eq!(dir.finds(A), [], "{at}");
        }
        for end in 0..bytes.len() {
            std::fs::write(&file, &bytes[..end]).expect("it is ours");
            assert_eq!(dir.finds(A), [], "up to {end}");
        }
        // One of another number is none.
        std::fs::write(&file, &bytes).expect("it is ours");
        std::fs::rename(&file, dir.0.join("2")).expect("it is ours");
        assert_eq!(dir.finds(A), []);
    }

    /// Without the key all stays as it is until the person removes all, and what is kept from then on is by the key of then.
    #[test]
    fn what_does_not_open_stays_until_all_goes() {
        let dir = Dir::new("unopened");
        dir.session(|of| of.puts(A, (Some("k"), Some("1"))));
        let file = dir.0.join("1");
        let bytes = std::fs::read(&file).expect("it is there");
        let none = || {
            Err(NoKey {
                why: "it is locked".to_owned(),
                is_lost: false,
            })
        };
        for other in [none(), Ok(key(9))] {
            let is_kept = other.is_ok();
            let mut storage = dir.storage(other);
            assert_eq!(storage.found(A).len(), 0);
            assert!(storage.has_unopened());
            storage.puts(A, (Some("k"), Some("2")));
            storage.removes(|_| true);
            storage.ends();
            assert_eq!(std::fs::read(&file).expect("it stays"), bytes, "{is_kept}");
        }
        // What another site keeps meanwhile takes the place of nothing, and with the key of before all is there again.
        let mut storage = dir.storage(Ok(key(9)));
        storage.puts("https://b.test", (Some("k"), Some("4")));
        storage.ends();
        assert_eq!(dir.finds(A), pairs(&[("k", "1")]));
        let mut storage = dir.storage(Ok(key(9)));
        let found = storage.found("https://b.test").len();
        assert_eq!((found, storage.has_unopened()), (1, true));
        drop(storage);
        std::fs::remove_file(dir.0.join("2")).expect("it is ours");
        // By the key of before it opens, and is by that of now from then on.
        let mut storage = dir.storage(Ok(key(3)));
        assert_eq!(storage.found(A).len(), 1);
        storage.ends();
        let mut storage = dir.storage(Ok(key(4)));
        assert_eq!(storage.found(A).len(), 1);
        storage.ends();
        let mut storage = dir.storage(none());
        assert!(storage.has_unopened());
        storage.begins_anew(none());
        assert!(!storage.has_unopened());
        assert_eq!(std::fs::read_dir(&dir.0).expect("it is there").count(), 0);
        storage.begins_anew(Ok(key(2)));
        storage.stored(A, (Some("k"), Some("3")));
        storage.ends();
        assert_eq!(dir.finds(A), pairs(&[("k", "3")]));
    }

    /// What a site has behind the person's password opens by the key of that alone, and nothing has to be read to put it there.
    #[test]
    fn a_locked_site_opens_by_its_key_alone() {
        let dir = Dir::new("lock");
        let own = |of: u8| Lock::Opens(Secret::of(&mut Key::from([of; 32])));
        const BANK: &str = "https://www.bank.test";
        dir.session(|of| {
            of.puts(BANK, (Some("k"), Some("1")));
            of.puts(A, (Some("k"), Some("2")));
        });
        dir.session(|of| {
            of.locks("bank.test", own(7));
            of.puts("https://bank.test", (Some("l"), Some("3")));
            of.puts(BANK, (Some("m"), Some("4")));
            of.locks("bank.test", Lock::Closes);
            assert_eq!(of.found(BANK).len(), 0);
            of.stored(BANK, (Some("k"), Some("nobody's")));
            of.locks("bank.test", own(7));
            assert_eq!(of.found(BANK).len(), 2);
        });
        assert_eq!(dir.finds(BANK), []);
        assert_eq!(dir.finds(A), pairs(&[("k", "2")]));
        dir.session(|of| {
            of.locks("bank.test", own(8));
            assert_eq!(of.found(BANK).len(), 0);
            of.locks("bank.test", own(7));
            assert_eq!(of.found("https://bank.test").len(), 1);
            of.locks("bank.test", Lock::Goes);
        });
        assert_eq!(dir.finds(BANK), pairs(&[("k", "1"), ("m", "4")]));
        assert_eq!(dir.finds("https://bank.test"), pairs(&[("l", "3")]));
    }

    /// The file of an item that is written again and again stays within its bound.
    #[test]
    fn a_file_does_not_grow_with_what_is_written_over() {
        let dir = Dir::new("grows");
        dir.session(|of| {
            for at in 0..200 {
                of.puts(A, (Some("k"), Some(&format!("{at}{}", "x".repeat(1000)))));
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
