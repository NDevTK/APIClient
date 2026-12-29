//! The files of the databases of one storage key: `Databases`, which has their names, and a log for each, `D` with its number, whose records are the commits
//! one behind the other. A log that has much more in it than its database needs is written anew as it is read.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use apiclient_messages::databases::{
    Beside, Commit, DATABASES, Entry, Head, Listed, Named, Names, Store, Units,
};
use apiclient_messages::{Bytes, List, Request};
use apiclient_sandbox::platform::replaces;
use apiclient_seal::{Place, Records, SiteKey, opened, puts, text_of, value_of, whole};

use super::disk::MOST;

const NAMES: &str = "Databases";
/// A log this much longer than what it says is written anew.
const SPARE: u64 = 64 * 1024;
/// How long a log is at least before it is looked at for that.
const ROOM: u64 = 1 << 20;

/// How long `Databases` may be, whatever its site may keep: it is written whole as a version changes.
const LARGEST_NAMES: u64 = 16 << 20;

/// How much one database may keep, whatever its site may: a page that opens it has all of it in its memory, and so has this as it reads it.
const LARGEST: u64 = 512 << 20;

struct One {
    of: Named,
    /// The length of its log, and how long that may be before it is written anew.
    bytes: u64,
    most: u64,
    /// Where the next commit goes, once the log was read, or while nothing went wrong as it was written.
    place: Option<Option<Place>>,
}

/// Where the files are, their key, and what stands before their names where they are sealed.
pub struct Files<'a> {
    pub dir: &'a Path,
    pub key: &'a SiteKey,
    pub number: u32,
}

impl Files<'_> {
    fn name(&self, file: &str) -> String {
        format!("{}/{file}", self.number)
    }
}

#[derive(Default)]
pub struct Databases {
    all: Vec<One>,
    /// The length of `Databases`.
    names: u64,
}

/// What a database has, as its commits leave it.
#[derive(Default)]
struct State {
    version: u64,
    last: u32,
    stores: BTreeMap<u32, StoreState>,
}

/// What a record has beside its key.
type Kept = (List<Beside, { 1 << 24 }>, Bytes<{ Request::BODY }>);

struct StoreState {
    head: Head,
    next: u64,
    /// By their keys, which are the same bytes for the same key.
    records: BTreeMap<Vec<u8>, Kept>,
}

impl State {
    /// A store that is new without a head is none of ours, and is passed over.
    fn takes(&mut self, commit: &Commit) {
        (self.version, self.last) = (commit.version, self.last.max(commit.last));
        self.stores
            .retain(|number, _| !commit.gone.iter().any(|of| of == number));
        for said in commit.stores.iter() {
            if let (Some(head), false) = (&said.head, self.stores.contains_key(&said.number)) {
                let new = StoreState {
                    head: head.clone(),
                    next: said.next,
                    records: BTreeMap::new(),
                };
                self.stores.insert(said.number, new);
            }
            let Some(store) = self.stores.get_mut(&said.number) else {
                continue;
            };
            if let Some(head) = &said.head {
                store.head = head.clone();
            }
            store.next = said.next;
            if said.is_cleared {
                store.records.clear();
            }
            for key in said.gone.iter() {
                store.records.remove(&key[..]);
            }
            for of in said.entries.iter() {
                let kept = (of.beside.clone(), of.value.clone());
                store.records.insert(of.key.to_vec(), kept);
            }
        }
    }

    /// All of it as one commit, or none where it has more than one may have.
    fn whole(self) -> Option<Commit> {
        let store = |(number, of): (u32, StoreState)| {
            let entry = |(key, (beside, value)): (Vec<u8>, _)| {
                Some(Entry {
                    key: Bytes::new(key)?,
                    beside,
                    value,
                })
            };
            let entries = of.records.into_iter().map(entry);
            Some(Store {
                number,
                head: Some(of.head),
                next: of.next,
                is_cleared: true,
                gone: List::new(Vec::new())?,
                entries: List::new(entries.collect::<Option<Vec<_>>>()?)?,
            })
        };
        let stores = self.stores.into_iter().map(store);
        Some(Commit {
            version: self.version,
            last: self.last,
            gone: List::new(Vec::new())?,
            stores: List::new(stores.collect::<Option<Vec<_>>>()?)?,
        })
    }
}

impl Databases {
    /// Those that stand there. A log that `Databases` does not name is of one that never came to be, and goes.
    pub fn read(files: &Files<'_>) -> Databases {
        let sealed = apiclient_seal::read(&files.dir.join(NAMES), MOST).unwrap_or_default();
        let names = Some(&sealed).filter(|bytes| !bytes.is_empty());
        let names = names.and_then(|bytes| opened(files.key, &files.name(NAMES), bytes));
        let names: Option<Names> = names.and_then(|text| value_of(&text));
        let mut all: Vec<One> = Vec::new();
        for of in names.iter().flat_map(|names| names.all.iter()) {
            let bytes = std::fs::metadata(files.dir.join(log(of.number)));
            all.extend(bytes.ok().map(|file| One {
                of: of.clone(),
                bytes: file.len(),
                most: ROOM,
                place: None,
            }));
        }
        let known: Vec<String> = all.iter().map(|one| log(one.of.number)).collect();
        for of in std::fs::read_dir(files.dir).into_iter().flatten().flatten() {
            let name = of.file_name().to_string_lossy().into_owned();
            let is_log = name
                .strip_prefix('D')
                .is_some_and(|of| of.parse::<u32>().is_ok());
            if is_log && !known.contains(&name) {
                let _ = std::fs::remove_file(of.path());
            }
        }
        Databases {
            all,
            names: sealed.len() as u64,
        }
    }

    pub fn bytes(&self) -> u64 {
        self.all.iter().map(|of| of.bytes).sum::<u64>() + self.names
    }

    /// How many bytes more this commit takes, with the name of a database that is new.
    pub fn weighs(&self, name: &Units, commit: &Commit) -> u64 {
        text_of(commit).len() as u64 + self.adds(name)
    }

    fn adds(&self, name: &Units) -> u64 {
        let of = Named {
            name: name.clone(),
            number: 0,
            version: 0,
        };
        let is_new = self.at(name).is_none();
        if is_new { text_of(&of).len() as u64 } else { 0 }
    }

    /// Whether so much more is too much for this one, or its name for those of all.
    pub fn is_full(&self, name: &Units, more: u64) -> bool {
        let at = self.at(name);
        let bytes = at.map_or(0, |at| self.all[at].bytes);
        bytes.saturating_add(more) > LARGEST
            || at.is_none() && self.all.len() >= DATABASES
            || self.names + self.adds(name) > LARGEST_NAMES
    }

    pub fn lists(&self) -> Vec<Listed> {
        let one = |of: &One| Listed {
            name: of.of.name.clone(),
            version: of.of.version,
        };
        self.all.iter().map(one).collect()
    }

    fn at(&self, name: &Units) -> Option<usize> {
        self.all.iter().position(|of| of.of.name == *name)
    }

    /// What the database has: version 0 where there is none. None where it is more than one answer may have.
    pub fn found(&mut self, files: &Files<'_>, name: &Units) -> std::io::Result<Option<Commit>> {
        let Some(at) = self.at(name) else {
            return Ok(State::default().whole());
        };
        let one = &mut self.all[at];
        let (path, sealed) = (files.dir.join(log(one.of.number)), log(one.of.number));
        let sealed = files.name(&sealed);
        let bytes = apiclient_seal::read(&path, MOST)?;
        let mut records = Records::of(&sealed, &bytes);
        let (mut state, mut read) = (State::default(), 0);
        while let Some(commit) = records.next(files.key).and_then(|of| value_of(&of)) {
            state.takes(&commit);
            read = bytes.len() - records.rest().len();
        }
        if read < bytes.len() {
            // What a crash left half written: the next would stand behind something that nobody can read.
            let file = std::fs::OpenOptions::new().write(true).open(&path)?;
            file.set_len(read as u64)?;
        }
        if state.version == 0 {
            // It says nothing: somebody changed it.
            self.all.remove(at);
            self.names(files)?;
            std::fs::remove_file(&path)?;
            return Ok(state.whole());
        }
        (one.place, one.bytes) = (Some(records.place()), read as u64);
        let is_behind = one.of.version != state.version;
        one.of.version = state.version;
        let whole = state.whole();
        if let Some(whole) = &whole {
            let text = text_of(whole);
            if one.bytes > 2 * text.len() as u64 + SPARE {
                let (mut out, mut place) = (Vec::new(), None);
                puts(&mut out, files.key, &sealed, &mut place, &text);
                replaces(&path, &out)?;
                (one.place, one.bytes) = (Some(place), out.len() as u64);
            }
        }
        one.most = ROOM.max(2 * one.bytes);
        if is_behind {
            self.names(files)?;
        }
        Ok(whole)
    }

    /// Behind this the commit is in its file, so the next session has it whatever becomes of the browser.
    ///
    /// Residual. Not covered: §2.7 Transactions, a `durability` of "strict", for which Chrome has the system write the file out before
    /// `complete`; a page is told "strict" and gets what "relaxed" is. The next diff builds: the transaction's durability in
    /// `Does::Commits`, and `sync_data` for it on a thread that no other site waits for. Absence shows as: the last commits of such a page
    /// are gone after the power went.
    pub fn keeps(
        &mut self,
        files: &Files<'_>,
        name: &Units,
        commit: &Commit,
    ) -> std::io::Result<()> {
        let mut at = self.at(name);
        if commit.version == 0 {
            if let Some(at) = at {
                let one = self.all.remove(at);
                self.names(files)?;
                let _ = std::fs::remove_file(files.dir.join(log(one.of.number)));
            }
            return Ok(());
        }
        if at.is_some_and(|at| self.all[at].place.is_none()) {
            self.found(files, name)?;
            // It is none any more where its file says nothing.
            at = self.at(name);
        }
        let at = match at {
            Some(at) => at,
            None => {
                let is_free = |number: &u32| !self.all.iter().any(|of| of.of.number == *number);
                self.all.push(One {
                    of: Named {
                        name: name.clone(),
                        number: (1..).find(is_free).expect("a free number"),
                        version: 0,
                    },
                    bytes: 0,
                    most: ROOM,
                    place: Some(None),
                });
                self.all.len() - 1
            }
        };
        let one = &mut self.all[at];
        let file = log(one.of.number);
        let mut record = Vec::new();
        let mut place = one.place.take().expect("the log was read");
        let sealed = files.name(&file);
        puts(
            &mut record,
            files.key,
            &sealed,
            &mut place,
            &text_of(commit),
        );
        let mut log = std::fs::OpenOptions::new();
        let log = match one.bytes {
            // One that a crash left may stand here.
            0 => log.create(true).write(true).truncate(true),
            _ => log.append(true),
        };
        let file = log.open(files.dir.join(&file));
        if let Err(why) = file.and_then(|mut file| file.write_all(&record)) {
            if one.of.version == 0 {
                self.all.remove(at);
            }
            return Err(why);
        }
        one.place = Some(place);
        one.bytes += record.len() as u64;
        let is_long = one.bytes > one.most;
        if std::mem::replace(&mut one.of.version, commit.version) != commit.version {
            self.names(files)?;
        }
        if is_long {
            self.found(files, name)?;
        }
        Ok(())
    }

    fn names(&mut self, files: &Files<'_>) -> std::io::Result<()> {
        let all = self.all.iter().map(|of| of.of.clone()).collect();
        let Some(all) = List::new(all) else {
            return Err(std::io::Error::other("too many databases"));
        };
        let text = text_of(&Names { all });
        let sealed = whole(files.key, &files.name(NAMES), &text);
        let to: PathBuf = files.dir.join(NAMES);
        replaces(&to, &sealed)?;
        self.names = sealed.len() as u64;
        Ok(())
    }
}

fn log(number: u32) -> String {
    format!("D{number}")
}

/// What a database has that is not there.
pub fn nothing() -> Commit {
    State::default().whole().expect("it is short")
}
