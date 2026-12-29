//! The files of the local storage, on a thread that has them and their keys alone: `<number>`, whose first record (host/seal) is the entry of a storage key
//! with the key to the others, each of which has some items as they were written.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use apiclient_messages::sealed::{Entry, OPEN, PASSWORD};
use apiclient_messages::visit::Written;
use apiclient_messages::{Field, Piece, Str};
use apiclient_net_stack::json_object;
use apiclient_sandbox::os_crypt::StoreKey;
use apiclient_sandbox::platform::replaces;
use apiclient_seal::{Lock, Locks, Place, Records, SiteKey, by_either, puts, text_of, value_of};

use crate::site_data_page;

/// More than a file has: the items of a key are no more than `kPerStorageAreaQuota` units of up to 3 bytes, twice, with some beside them.
const MOST: usize = 64 << 20;
/// More than the first record needs.
const HEAD: u64 = 8192;

/// What a storage key has in its file.
pub struct Found {
    pub number: u32,
    /// The length of the file.
    pub bytes: u64,
    /// In seconds since 1970.
    pub used: u64,
    /// Its entry has a lock: until that is open the file stays as it is.
    pub is_locked: bool,
    /// It is to be written anew, by the key of now.
    pub is_old: bool,
}

/// What a page wrote, one after the other: no key where all goes, and no value where the item goes.
pub type Items = Vec<(Option<String>, Option<String>)>;

pub enum Job {
    /// These bytes of `item` go behind the others.
    Appends(u32, Vec<u8>),
    /// The file has these for this storage key from now on.
    Is(u32, String, Vec<u8>),
    Reads(String, u32),
    Goes(u32),
    Locks(String, Lock),
}

pub enum Said {
    /// The files that stand there by their storage keys, the greatest number of all files, and whether there are some that did not open.
    Found(BTreeMap<String, Found>, u32, bool),
    /// What a page wrote to that key, and whether the file is to be written anew, or none where the disk does not give it.
    Read(String, Option<(Items, bool)>),
    /// The file was not written.
    Failed(u32),
    /// The site was opened, or is behind no password any more, and these of its files that were locked are open.
    Opened(String, Vec<u32>),
}

struct Own {
    storage_key: String,
    entry: Entry,
    /// None while the entry is locked.
    key: Option<SiteKey>,
    /// None until it was read.
    place: Option<Place>,
}

pub struct Files {
    dir: PathBuf,
    key: StoreKey,
    all: BTreeMap<u32, Own>,
    locks: Locks,
}

pub fn seconds(of: SystemTime) -> u64 {
    of.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn says(what: &str, why: &std::io::Error) {
    eprintln!(
        "[host] @LOCALSTORAGE {}",
        json_object!("what": what, "why": why.to_string())
    );
}

/// An entry as it stands in a record: its length and its bytes. None for one that no page of ours wrote, as it is too long.
pub fn item(key: Option<&str>, value: Option<&str>) -> Option<Vec<u8>> {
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

/// Those of a record, up to one that is none.
fn items(mut rest: &[u8], to: &mut Items) {
    while let Some((length, behind)) = rest.split_first_chunk() {
        let length = u32::from_le_bytes(*length) as usize;
        let one = behind.split_at_checked(length);
        let Some((Ok(written), behind)) =
            one.map(|(one, behind)| (Piece::whole::<Written>(one), behind))
        else {
            return;
        };
        let text = |of: Option<_>| of.map(|of: Str<_>| of.to_string());
        to.push((written.key.map(|of| of.to_string()), text(written.value)));
        rest = behind;
    }
}

/// The numbers of the files that stand in the directory.
fn numbers(dir: &Path) -> impl Iterator<Item = u32> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    all.filter_map(|of| of.file_name().to_str()?.parse().ok())
}

impl Files {
    pub fn of(dir: PathBuf, key: StoreKey) -> Files {
        Files {
            dir,
            key,
            all: BTreeMap::new(),
            locks: Locks::new(|key, site| site_data_page::is_of(key, Some(site))),
        }
    }

    fn at(&self, number: u32) -> PathBuf {
        self.dir.join(number.to_string())
    }

    /// The storage key of each file. One that does not open stays where it is.
    pub fn finds(&mut self) -> Said {
        let mut all = BTreeMap::new();
        let (mut last, mut has_others) = (0, false);
        for number in numbers(&self.dir).collect::<Vec<_>>() {
            // One that does not open has its number all the same: another file by that would take its place.
            last = last.max(number);
            match self.found(number) {
                Some((key, found)) => _ = all.insert(key, found),
                None => has_others = true,
            }
        }
        Said::Found(all, last, has_others)
    }

    fn found(&mut self, number: u32) -> Option<(String, Found)> {
        let mut first = Vec::new();
        let file = File::open(self.at(number)).ok()?;
        let about = file.metadata().ok()?;
        file.take(HEAD).read_to_end(&mut first).ok()?;
        let name = number.to_string();
        let opens = |key: &_| Records::of(&name, &first).next(key);
        let (text, is_old) = by_either(&self.key, opens)?;
        let entry: Entry = value_of(&text)?;
        let storage_key = entry.site.as_ref()?.to_string();
        let found = Found {
            number,
            bytes: about.len(),
            used: about.modified().map_or(0, seconds),
            is_locked: entry.lock != OPEN,
            is_old,
        };
        let own = Own {
            storage_key: storage_key.clone(),
            key: self.locks.opens(&entry),
            entry,
            place: None,
        };
        self.all.insert(number, own);
        Some((storage_key, found))
    }

    fn reads(&mut self, number: u32) -> Option<(Items, bool)> {
        let mut all = Vec::new();
        let path = self.at(number);
        let own = self.all.get_mut(&number)?;
        let key = own.key.as_ref()?;
        let bytes = match apiclient_seal::read(&path, MOST) {
            Ok(bytes) => bytes,
            Err(why) => {
                says("the items of a site", &why);
                return None;
            }
        };
        let name = number.to_string();
        let mut records = Records::of(&name, &bytes);
        let head = [Some(&self.key.key), self.key.before.as_ref()];
        let is_there = head
            .into_iter()
            .flatten()
            .any(|key| records.next(key).is_some());
        while is_there && let Some(text) = records.next(key) {
            items(&text, &mut all);
        }
        // The browser ended while it wrote, or the disk was full.
        let is_broken = !records.is_whole();
        own.place = records.place();
        // When it was used is of no weight where the system does not take it.
        let file = File::options().append(true).open(&path);
        let _ = file.and_then(|file| file.set_modified(SystemTime::now()));
        Some((all, is_broken))
    }

    /// Does this, and says what came of it where somebody waits for that.
    pub fn does(&mut self, job: Job) -> Option<Said> {
        let (number, done) = match job {
            Job::Reads(key, number) => return Some(Said::Read(key, self.reads(number))),
            Job::Locks(site, lock) => return self.locks(site, lock),
            Job::Appends(number, text) => (number, self.appends(number, &text)),
            Job::Is(number, key, text) => (number, self.is(number, &key, &text)),
            Job::Goes(number) => {
                self.all.remove(&number);
                (number, self.goes(number))
            }
        };
        let why = done.err()?;
        says("what a site keeps", &why);
        Some(Said::Failed(number))
    }

    /// Every file goes, those that would not open too.
    pub fn goes_all(&self) {
        for number in numbers(&self.dir).collect::<Vec<_>>() {
            if let Err(why) = self.goes(number) {
                says("what a site kept", &why);
            }
        }
    }

    fn goes(&self, number: u32) -> std::io::Result<()> {
        match std::fs::remove_file(self.at(number)) {
            Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
            _ => Ok(()),
        }
    }

    fn appends(&mut self, number: u32, text: &[u8]) -> std::io::Result<()> {
        let path = self.at(number);
        let own = self.all.get_mut(&number);
        let own = own.filter(|own| own.place.is_some());
        let not_read = || std::io::Error::other("the file was not read");
        let own = own.ok_or_else(not_read)?;
        let key = own.key.as_ref().ok_or_else(not_read)?;
        let mut bytes = Vec::new();
        puts(&mut bytes, key, &number.to_string(), &mut own.place, text);
        let mut file = File::options().append(true).open(path)?;
        file.write_all(&bytes)
    }

    fn is(&mut self, number: u32, storage_key: &str, text: &[u8]) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let key = SiteKey::drawn();
        let entry = key.entry(storage_key, self.locks.by(storage_key));
        if entry.site.is_none() {
            // No server has an address so long.
            return Ok(());
        }
        let (mut bytes, mut place, name) = (Vec::new(), None, number.to_string());
        puts(
            &mut bytes,
            &self.key.key,
            &name,
            &mut place,
            &text_of(&entry),
        );
        puts(&mut bytes, &key, &name, &mut place, text);
        let own = Own {
            storage_key: storage_key.to_owned(),
            entry,
            key: Some(key),
            place,
        };
        self.all.insert(number, own);
        replaces(&self.at(number), &bytes)
    }

    /// A site is behind the person's password from now on, or not, or was opened or closed: each of its files stands so behind this. A whole one is
    /// written anew where its lock is another, since its records are bound to the first.
    fn locks(&mut self, site: String, lock: Lock) -> Option<Said> {
        let is_closed = matches!(lock, Lock::Closes);
        self.locks.stands(&site, lock);
        let is_its = |own: &Own| self.locks.is_of(&own.storage_key, &site);
        let its = self.all.iter().filter(|(_, own)| is_its(own));
        let its: Vec<u32> = its.map(|(number, _)| *number).collect();
        let mut opened = Vec::new();
        for number in its {
            let own = self.all.get_mut(&number).expect("just seen");
            if is_closed {
                (own.key, own.place) = (None, None);
                continue;
            }
            if own.key.is_none() {
                own.key = self.locks.opens(&own.entry);
                opened.extend(own.key.is_some().then_some(number));
                continue;
            }
            let is_locked = own.entry.lock == PASSWORD;
            if is_locked == self.locks.by(&own.storage_key).is_some() {
                continue;
            }
            let storage_key = own.storage_key.clone();
            let done = self
                .whole(number)
                .and_then(|text| self.is(number, &storage_key, &text));
            if let Err(why) = done {
                says("what a site keeps", &why);
            }
        }
        (!is_closed).then_some(Said::Opened(site, opened))
    }

    /// All that pages wrote to the file.
    fn whole(&mut self, number: u32) -> std::io::Result<Vec<u8>> {
        let read = self.reads(number);
        let (items, _) = read.ok_or_else(|| std::io::Error::other("the file was not read"))?;
        let all = items
            .iter()
            .filter_map(|(key, value)| item(key.as_deref(), value.as_deref()));
        Ok(all.flatten().collect())
    }
}
