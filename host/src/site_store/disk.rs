//! The files of a site store, sealed (host/seal). `Sites` has a `Shelf` for each storage key, by the store's own key. The directory of its number has
//! `Caches`, a log of what became of the caches, the body of each entry in a file named by the number of that, and `Workers`, the registrations of
//! service workers as they are, and what `databases` has of its databases, all by the key that the shelf has.
//! No name is of a site's own making. What a crash left half written is gone at the next start: the end of a log, and files that no shelf names.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use apiclient_messages::caches::{Cache, Change, Does, Done, Entry, Head, Header, Kind, New, Of};
use apiclient_messages::databases;
use apiclient_messages::own::{ROOM, Weighs};
use apiclient_messages::sealed::{Entry as Sealed, OPEN, Shelf, Shelves};
use apiclient_messages::service_workers::Asked;
use apiclient_messages::{Bytes, Field, List, Piece, Str};
use apiclient_net_stack::json_object;
use apiclient_sandbox::os_crypt::StoreKey;
use apiclient_sandbox::platform::{self, replaces};
use apiclient_seal::{
    Lock, Locks, Place, Records, SiteKey, by_either, opened, puts, text_of, value_of, whole,
};

use super::databases::{self as site_databases, Databases, Files};
use super::{Asks, Kept, Listed};
use crate::databases::Came;
use crate::site_data_page;
use crate::solving::random;

const SITES: &str = "Sites";
const CACHES: &str = "Caches";
const WORKERS: &str = "Workers";
/// More than `Sites`, and more than a log or a body has: what is longer is none of ours, and is not read.
const MOST_SITES: usize = 256 << 20;
pub const MOST: usize = 1 << 30;

/// `kPaddingRange` of Chromium's padding_key.cc: how much more a reply may seem to take of which the site is not to know the size.
const PADDING: u64 = 14431 * 1024;

pub struct Disk {
    dir: PathBuf,
    /// None where nothing is kept: there is no key, or that of what stands there is another.
    key: Option<StoreKey>,
    sites: BTreeMap<String, Site>,
    /// How many bytes the disk has in all and free: `platform::disk`.
    room: fn(&Path) -> std::io::Result<(u64, u64)>,
    /// Whether `Sites` says something else than `sites`.
    is_behind: bool,
    locks: Locks,
}

struct Site {
    /// The name of its directory.
    number: u32,
    /// In seconds since 1970.
    used: u64,
    bytes: u64,
    /// The storage key with the key of the directory as `Sites` has them, and that one where it is behind no lock.
    entry: Sealed,
    key: Option<SiteKey>,
    /// None until something is asked of it in this session.
    caches: Option<Caches>,
    /// How many of the bytes the registrations take, once that is read.
    workers: u64,
    databases: Databases,
}

#[derive(Default)]
struct Caches {
    /// Where the next record of the log goes.
    place: Option<Place>,
    /// The last number that a cache or an entry was given.
    last: u32,
    all: Vec<Stored>,
}

struct Stored {
    number: u32,
    name: Str<{ 64 * 1024 }>,
    /// Each with how many bytes it is taken to need.
    entries: Vec<(Entry, u64)>,
}

/// Chromium's quota_settings.cc: `kPoolSizeRatio`, `kPerStorageKeyTemporaryRatio` and the least of `kMustRemainAvailableFixed` and its ratio.
struct Quota {
    /// Of all sites, and of one.
    pool: u64,
    each: u64,
    /// What has to stay free.
    remains: u64,
}

impl Quota {
    fn of(all: u64) -> Quota {
        let pool = all / 10 * 8;
        Quota {
            pool,
            each: pool / 4 * 3,
            remains: (all / 100).min(1 << 30),
        }
    }
}

/// See `ROOM`. `all`: the size of the disk.
fn told_room(all: u64) -> u64 {
    all.div_ceil(1 << 30).saturating_mul(1 << 30).min(ROOM)
}

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

/// Says that a file could not be read or written.
pub fn says(what: &str, why: &std::io::Error) {
    eprintln!(
        "[host] @SITESTORAGE {}",
        json_object!("what": what, "why": why.to_string())
    );
}

impl Disk {
    pub fn at(dir: PathBuf, key: Option<StoreKey>) -> Disk {
        Disk::with(dir, key, platform::disk)
    }

    fn with(
        dir: PathBuf,
        key: Option<StoreKey>,
        room: fn(&Path) -> std::io::Result<(u64, u64)>,
    ) -> Disk {
        let mut disk = Disk {
            dir,
            key,
            sites: BTreeMap::new(),
            room,
            is_behind: false,
            locks: Locks::new(|key, site| site_data_page::is_of(key, Some(site))),
        };
        match disk.key.as_ref().map(|key| disk.shelves(key)) {
            Some(Some((all, is_old))) => {
                disk.sites = all.all.iter().filter_map(site).collect();
                disk.is_behind = is_old;
                disk.tidies();
            }
            // What stands there stays, and nothing is written beside it.
            Some(None) => disk.key = None,
            None => {}
        }
        disk
    }

    /// What `Sites` says, and whether that is by the key of before. None where it does not open.
    fn shelves(&self, key: &StoreKey) -> Option<(Shelves, bool)> {
        let bytes = match apiclient_seal::read(&self.dir.join(SITES), MOST_SITES) {
            Ok(bytes) => bytes,
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                let all = List::new(Vec::new()).expect("none");
                return Some((Shelves { all }, false));
            }
            Err(why) => {
                says("the list of the sites", &why);
                return None;
            }
        };
        let (text, is_old) = by_either(key, |key| opened(key, SITES, &bytes))?;
        Some((value_of(&text)?, is_old))
    }

    /// The directories go that no shelf names.
    fn tidies(&self) {
        let known: HashSet<String> = self
            .sites
            .values()
            .map(|of| of.number.to_string())
            .collect();
        for of in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let name = of.file_name().to_string_lossy().into_owned();
            // A directory of ours has a number for its name.
            if name.parse::<u32>().is_ok() && !known.contains(&name) {
                let _ = std::fs::remove_dir_all(of.path());
            }
        }
    }

    /// Nothing is asked for now: the list of the sites is written, over the old one by a rename.
    pub fn settles(&mut self) {
        let Some(key) = self.key.as_ref().filter(|_| self.is_behind) else {
            return;
        };
        self.is_behind = false;
        let shelf = |of: &Site| Shelf {
            entry: of.entry.clone(),
            number: of.number,
            used: of.used,
            bytes: of.bytes,
        };
        let all = List::new(self.sites.values().map(shelf).collect());
        let text = text_of(&Shelves {
            all: all.expect("no person was on so many"),
        });
        let sealed = whole(&key.key, SITES, &text);
        if let Err(why) = replaces(&self.dir.join(SITES), &sealed) {
            says("the list of the sites", &why);
        }
    }

    /// Whether files stand there that do not open.
    pub fn has_unopened(&self) -> bool {
        let is_there = || std::fs::read_dir(&self.dir).is_ok_and(|mut all| all.next().is_some());
        self.key.is_none() && is_there()
    }

    /// All goes, also what does not open, and what comes is kept by this key, or not at all.
    pub fn begins_anew(&mut self, key: Option<StoreKey>) {
        (self.sites, self.is_behind) = (BTreeMap::new(), false);
        self.key = key;
        if let Err(why) = std::fs::remove_dir_all(&self.dir)
            && why.kind() != std::io::ErrorKind::NotFound
        {
            says("what the sites kept", &why);
            self.key = None;
        }
    }

    /// Every file of a key counts, whatever is in it.
    pub fn lists(&self) -> Vec<Listed> {
        let one = |(key, of): (&String, &Site)| {
            let dir = self.dir.join(of.number.to_string());
            let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
            let bytes = files.filter_map(|file| Some(file.metadata().ok()?.len()));
            (key.clone(), bytes.sum(), of.used)
        };
        self.sites.iter().map(one).collect()
    }

    /// The person takes away what each key has of which this is true.
    pub fn removes(&mut self, is_its: impl Fn(&str) -> bool) {
        let its = self.sites.keys().filter(|key| is_its(key));
        for key in its.cloned().collect::<Vec<_>>() {
            self.loses(&key);
        }
    }

    /// The lock of a site stands so from now on, on the disk too behind this.
    pub fn locks(&mut self, site: &str, lock: Lock) {
        let is_closed = matches!(lock, Lock::Closes);
        self.locks.stands(site, lock);
        for (key, of) in &mut self.sites {
            if !self.locks.is_of(key, site) {
                continue;
            }
            if is_closed {
                (of.key, of.caches) = (None, None);
                of.databases = Databases::default();
            } else if of.key.is_none() {
                of.key = self.locks.opens(&of.entry);
            }
            if let Some(own) = &of.key {
                of.entry = own.entry(key, self.locks.by(key));
                self.is_behind = true;
            }
        }
        self.settles();
    }

    fn loses(&mut self, key: &str) {
        if let Some(of) = self.sites.remove(key) {
            let _ = std::fs::remove_dir_all(self.dir.join(of.number.to_string()));
            self.is_behind = true;
        }
    }

    pub fn does(&mut self, asks: Asks) -> Kept {
        let Asks {
            key,
            does,
            is_visits,
        } = asks;
        if let Does::Reads { entry } = does {
            return Kept::Body(self.reads(&key, entry));
        }
        if does == Does::Finds {
            return Kept::Done(self.finds(&key));
        }
        if !is_visits {
            return Kept::Done(Done::Apart);
        }
        let done = self.changes(&key, does);
        Kept::Done(done.unwrap_or_else(|why| {
            says("what a site keeps", &why);
            Done::Apart
        }))
    }

    /// The caches of a key, or none where it keeps nothing or is behind a lock.
    fn known(&mut self, key: &str) -> Option<(PathBuf, &mut Site)> {
        let site = self.sites.get_mut(key).filter(|of| of.key.is_some())?;
        let dir = self.dir.join(site.number.to_string());
        if site.caches.is_none() {
            let caches = site.reads_log(&dir);
            let workers = std::fs::metadata(dir.join(WORKERS));
            site.workers = workers.map_or(0, |of| of.len());
            site.databases = Databases::read(&site.files(&dir));
            site.caches = Some(caches);
            (site.used, site.bytes) = (now(), site.weighs());
            self.is_behind = true;
        }
        Some((dir, site))
    }

    /// Residual. Not covered: an entry that was replaced since a path of a solver found it, as one that begins late does. The next diff builds: the files
    /// of a session's entries kept until no page of the key is there. Absence shows as: a path whose reply from a cache fails, where its visit's did
    /// not.
    fn reads(&mut self, key: &str, entry: u32) -> Option<Vec<u8>> {
        let (dir, site) = self.known(key)?;
        let entry = site.caches().entry(entry)?;
        (!is_opaque(entry.head.kind)).then_some(())?;
        let file = entry.number.to_string();
        site.opens(&dir, &file)
    }

    fn finds(&mut self, key: &str) -> Done {
        let Some((_, site)) = self.known(key) else {
            return Done::Found {
                caches: List::new(Vec::new()).expect("none"),
            };
        };
        let cache = |of: &Stored| {
            let entries = of.entries.iter().map(|(of, _)| shown(of)).collect();
            Some(Cache {
                number: of.number,
                name: of.name.clone(),
                entries: List::new(entries)?,
            })
        };
        let caches: Option<Vec<Cache>> = site.caches().all.iter().map(cache).collect();
        match caches.and_then(List::new) {
            Some(caches) => Done::Found { caches },
            None => Done::Apart,
        }
    }

    /// Has a place for a key that keeps nothing yet. False where none is to be kept: there is no key to seal by, or what it keeps is behind a lock.
    fn adds(&mut self, key: &str) -> std::io::Result<bool> {
        let own = SiteKey::drawn();
        let entry = own.entry(key, self.locks.by(key));
        // No server has an address so long that an entry has none.
        if self.key.is_none() || self.sites.contains_key(key) || entry.site.is_none() {
            return Ok(false);
        }
        let numbers: HashSet<u32> = self.sites.values().map(|of| of.number).collect();
        let number = (1..)
            .find(|of| !numbers.contains(of))
            .expect("a free number");
        let site = Site {
            number,
            used: now(),
            bytes: 0,
            entry,
            key: Some(own),
            caches: Some(Caches::default()),
            workers: 0,
            databases: Databases::default(),
        };
        std::fs::create_dir_all(self.dir.join(number.to_string()))?;
        self.sites.insert(key.to_owned(), site);
        self.is_behind = true;
        // Before anything stands in it, which the next start would take for one that nobody has.
        self.settles();
        Ok(true)
    }

    /// Service Workers Appendix A "Query Cache" with no options, of the cache of this name or of each in turn: the first entry that answers it.
    pub fn found(&mut self, key: &str, name: Option<&str>, asked: &Asked) -> Option<u32> {
        if &asked.method[..] != "GET" {
            return None;
        }
        let bare = |address: &str| address.split('#').next().map(str::to_owned);
        let address = bare(&asked.address);
        let (_, site) = self.known(key)?;
        let all = site.caches().all.iter();
        let all = all.filter(|of| name.is_none_or(|name| of.name[..] == *name));
        let mut entries = all.flat_map(|of| &of.entries);
        let is_it =
            |(of, _): &&(Entry, u64)| bare(&of.address) == address && !varies(of, &asked.headers);
        entries.find(is_it).map(|(of, _)| of.number)
    }

    /// All of the reply that this entry has.
    pub fn reply(&mut self, key: &str, entry: u32) -> Option<(Head, Vec<u8>)> {
        let (dir, site) = self.known(key)?;
        let entry = site.caches().entry(entry)?.clone();
        let body = match entry.has_body {
            true => site.opens(&dir, &entry.number.to_string())?,
            false => Vec::new(),
        };
        Some((entry.head, body))
    }

    pub fn workers(&mut self, key: &str) -> Option<Vec<u8>> {
        let (dir, site) = self.known(key)?;
        site.opens(&dir, WORKERS)
    }

    /// Writes them over the old ones by a rename. More than the site may keep is none of what the next session finds.
    pub fn keeps_workers(&mut self, key: &str, bytes: Option<&[u8]>) {
        let written = self.writes_workers(key, bytes);
        if let Err(why) = written {
            says("the service workers of a site", &why);
        }
    }

    fn writes_workers(&mut self, key: &str, bytes: Option<&[u8]>) -> std::io::Result<()> {
        if self.known(key).is_none() && (bytes.is_none() || !self.adds(key)?) {
            return Ok(());
        }
        let size = bytes.map_or(0, |bytes| bytes.len() as u64);
        let has_room = size <= self.sites[key].workers || self.has_room(key, size)?;
        let (dir, site) = self.known(key).expect("it is there now");
        let to = dir.join(WORKERS);
        match bytes.filter(|_| has_room) {
            Some(bytes) => {
                replaces(&to, &site.seals(WORKERS, bytes))?;
                site.workers = size;
            }
            None => {
                if site.workers > 0 {
                    std::fs::remove_file(&to)?;
                }
                site.workers = 0;
            }
        }
        site.bytes = site.weighs();
        self.is_behind = true;
        Ok(())
    }

    /// How much a key keeps.
    pub fn weighs(&mut self, key: &str) -> Weighs {
        let room = (self.room)(&self.dir);
        let room = room.map_or(ROOM, |(all, _)| told_room(all));
        let known = self.known(key);
        let of = known.map_or(Weighs::NOTHING, |(_, site)| site.kinds());
        Weighs { room, ..of }
    }

    /// The names and the versions of the databases of a key.
    pub fn lists_databases(&mut self, key: &str) -> Vec<databases::Listed> {
        let known = self.known(key);
        known.map_or(Vec::new(), |(_, site)| site.databases.lists())
    }

    /// What a database of a key has, or none where nothing would be kept of what a page does to it.
    pub fn finds_database(
        &mut self,
        key: &str,
        name: &databases::Units,
    ) -> Option<databases::Commit> {
        if self.known(key).is_none() {
            let may_keep = self.key.is_some() && !self.sites.contains_key(key);
            return may_keep.then(site_databases::nothing);
        }
        let (dir, site) = self.known(key).expect("just seen");
        let mut all = std::mem::take(&mut site.databases);
        let found = all.found(&site.files(&dir), name);
        site.databases = all;
        site.bytes = site.weighs();
        found.unwrap_or_else(|why| {
            says("a database", &why);
            None
        })
    }

    pub fn keeps_database(
        &mut self,
        key: &str,
        name: &databases::Units,
        commit: &databases::Commit,
    ) -> Came {
        let kept = self.writes_database(key, name, commit);
        kept.unwrap_or_else(|why| {
            says("a database", &why);
            Came::Apart
        })
    }

    fn writes_database(
        &mut self,
        key: &str,
        name: &databases::Units,
        commit: &databases::Commit,
    ) -> std::io::Result<Came> {
        if self.known(key).is_none() && !self.adds(key)? {
            return Ok(Came::Apart);
        }
        let is_deleted = commit.version == 0;
        let (_, site) = self.known(key).expect("it is there now");
        let more = site.databases.weighs(name, commit);
        // What it takes away is still there beside it.
        if !is_deleted && !self.has_room(key, more)? {
            return Ok(Came::TooMuch);
        }
        let (dir, site) = self.known(key).expect("it is there now");
        if !is_deleted && site.databases.is_full(name, more) {
            return Ok(Came::TooMuch);
        }
        let mut all = std::mem::take(&mut site.databases);
        let kept = all.keeps(&site.files(&dir), name, commit);
        site.databases = all;
        site.bytes = site.weighs();
        self.is_behind = true;
        kept.map(|()| Came::IsKept)
    }

    fn changes(&mut self, key: &str, does: Does) -> std::io::Result<Done> {
        if self.known(key).is_none() && (!matches!(does, Does::Opens { .. }) || !self.adds(key)?) {
            return Ok(Done::Apart);
        }
        let (dir, site) = self.known(key).expect("it is there now");
        let mut bodies = Vec::new();
        let mut sizes = Vec::new();
        let is_there = |site: &mut Site, cache: u32| site.caches().cache(cache).is_some();
        let change = match does {
            Does::Opens { name } => {
                let caches = site.caches();
                let known = caches.all.iter().find(|of| of.name == name);
                if let Some(known) = known {
                    let cache = known.number;
                    let change = Change::Opens { cache, name };
                    return Ok(Done::Changed { change });
                }
                let cache = caches.next();
                Change::Opens { cache, name }
            }
            Does::Deletes { cache } if is_there(site, cache) => Change::Deletes { cache },
            Does::TakesOut { cache, entries } if is_there(site, cache) => {
                Change::TakesOut { cache, entries }
            }
            Does::Puts { cache, entries } if is_there(site, cache) => {
                let mut new = Vec::new();
                let mut gone = Vec::new();
                for of in entries.iter() {
                    let Some(mut entry) = site.caches().made(of) else {
                        return Ok(Done::Apart);
                    };
                    let body = match (&of.of, &of.body) {
                        // A page has no body of an opaque one.
                        (Of::Entry { entry }, None) => site.opens(&dir, &entry.to_string()),
                        (_, body) => body.as_ref().map(|body| body.to_vec()),
                    };
                    entry.has_body = body.is_some();
                    gone.extend(site.caches().same(cache, &entry.address));
                    sizes.push(size(&entry, body.as_deref().unwrap_or_default()));
                    bodies.push((entry.number, body));
                    new.push(entry);
                }
                let (Some(gone), Some(entries)) = (List::new(gone), List::new(new)) else {
                    return Ok(Done::Apart);
                };
                Change::Puts {
                    cache,
                    gone,
                    entries,
                }
            }
            _ => return Ok(Done::Apart),
        };
        if !sizes.is_empty() && !self.has_room(key, sizes.iter().sum())? {
            return Ok(Done::TooMuch);
        }
        let (_, site) = self.known(key).expect("it is there");
        for (number, body) in bodies {
            if let Some(body) = body {
                let file = number.to_string();
                std::fs::write(dir.join(&file), site.seals(&file, &body))?;
            }
        }
        let mut log = std::fs::OpenOptions::new();
        let mut log = log.create(true).append(true).open(dir.join(CACHES))?;
        let mut place = site.caches().place.clone();
        let mut record = Vec::new();
        puts(
            &mut record,
            site.key(),
            &site.name(CACHES),
            &mut place,
            &logged(&change, &sizes),
        );
        log.write_all(&record)?;
        site.caches().place = place;
        let gone = site.caches().takes(&change, &sizes);
        site.bytes = site.weighs();
        for number in gone {
            let _ = std::fs::remove_file(dir.join(number.to_string()));
        }
        self.is_behind = true;
        Ok(Done::Changed {
            change: shown_change(change),
        })
    }

    /// Whether a site may keep so much more. Sites that nobody was on since the browser began go for it, the one first that was longest ago.
    fn has_room(&mut self, key: &str, more: u64) -> std::io::Result<bool> {
        let (all, _) = (self.room)(&self.dir)?;
        let quota = Quota::of(all);
        if self.sites[key].bytes.saturating_add(more) > quota.each {
            return Ok(false);
        }
        loop {
            let (_, free) = (self.room)(&self.dir)?;
            let kept: u64 = self.sites.values().map(|of| of.bytes).sum();
            let is_enough = free.saturating_sub(more) >= quota.remains;
            if is_enough && kept.saturating_add(more) <= quota.pool {
                return Ok(true);
            }
            let unused = self.sites.iter().filter(|(_, of)| of.caches.is_none());
            let Some((oldest, _)) = unused.min_by_key(|(_, of)| of.used) else {
                return Ok(false);
            };
            let oldest = oldest.clone();
            self.loses(&oldest);
        }
    }
}

/// A shelf of `Sites`, by its storage key.
fn site(of: &Shelf) -> Option<(String, Site)> {
    let key = SiteKey::of(&of.entry, None);
    // One that is open has its key.
    (key.is_some() || of.entry.lock != OPEN).then_some(())?;
    let site = Site {
        number: of.number,
        used: of.used,
        bytes: of.bytes,
        entry: of.entry.clone(),
        key,
        caches: None,
        workers: 0,
        databases: Databases::default(),
    };
    Some((of.entry.site.as_ref()?.to_string(), site))
}

impl Site {
    /// How many bytes it is taken to keep.
    fn weighs(&mut self) -> u64 {
        let of = self.kinds();
        of.caches + of.workers + of.databases
    }

    fn kinds(&mut self) -> Weighs {
        Weighs {
            caches: self.caches().bytes(),
            databases: self.databases.bytes(),
            workers: self.workers,
            ..Weighs::NOTHING
        }
    }

    fn files<'a>(&'a self, dir: &'a Path) -> Files<'a> {
        Files {
            dir,
            key: self.key(),
            number: self.number,
        }
    }

    fn caches(&mut self) -> &mut Caches {
        self.caches.as_mut().expect("`known` read it")
    }

    fn key(&self) -> &SiteKey {
        self.key
            .as_ref()
            .expect("`known` gives none that is locked")
    }

    /// What a file of the directory is called where it is sealed.
    fn name(&self, file: &str) -> String {
        format!("{}/{file}", self.number)
    }

    /// The bytes of a file of the directory that has this alone.
    fn seals(&self, file: &str, text: &[u8]) -> Vec<u8> {
        whole(self.key(), &self.name(file), text)
    }

    /// What `seals` was given for the file, or none where it is not there or has other bytes.
    fn opens(&self, dir: &Path, file: &str) -> Option<Vec<u8>> {
        let bytes = apiclient_seal::read(&dir.join(file), MOST).ok()?;
        opened(self.key(), &self.name(file), &bytes)
    }

    /// The caches that the log says. The files that no entry has are taken away.
    fn reads_log(&self, dir: &Path) -> Caches {
        let mut caches = Caches::default();
        let bytes = apiclient_seal::read(&dir.join(CACHES), MOST).unwrap_or_default();
        let name = self.name(CACHES);
        let mut records = Records::of(&name, &bytes);
        let mut whole = 0;
        while let Some((change, sizes)) = records.next(self.key()).and_then(|of| read_logged(&of)) {
            caches.takes(&change, &sizes);
            whole = bytes.len() - records.rest().len();
        }
        if whole < bytes.len() {
            // What comes next would stand behind something that nobody can read.
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(dir.join(CACHES));
            if let Err(why) = file.and_then(|file| file.set_len(whole as u64)) {
                says("the end of a log", &why);
            }
        }
        caches.place = records.place();
        let entries = caches.all.iter().flat_map(|of| &of.entries);
        let known: HashSet<String> = entries.map(|(of, _)| of.number.to_string()).collect();
        for of in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = of.file_name().to_string_lossy().into_owned();
            if name.parse::<u32>().is_ok() && !known.contains(&name) {
                let _ = std::fs::remove_file(of.path());
            }
        }
        caches
    }
}

impl Caches {
    fn next(&mut self) -> u32 {
        self.last += 1;
        self.last
    }

    fn bytes(&self) -> u64 {
        let entries = self.all.iter().flat_map(|of| &of.entries);
        entries.map(|(_, size)| size).sum()
    }

    fn cache(&mut self, number: u32) -> Option<&mut Stored> {
        self.all.iter_mut().find(|of| of.number == number)
    }

    fn entry(&self, number: u32) -> Option<&Entry> {
        let mut entries = self.all.iter().flat_map(|of| &of.entries);
        entries.find(|(of, _)| of.number == number).map(|of| &of.0)
    }

    /// The entries of a cache for the same address.
    fn same(&mut self, cache: u32, address: &str) -> Vec<u32> {
        let bare = |address: &str| address.split('#').next().map(str::to_owned);
        let entries = self.cache(cache).into_iter().flat_map(|of| &of.entries);
        let same = entries.filter(|(of, _)| bare(&of.address) == bare(address));
        same.map(|(of, _)| of.number).collect()
    }

    /// The entry that is to be kept, but whether it has a body, or none where who asks names what is not there.
    fn made(&mut self, of: &New) -> Option<Entry> {
        let head = match &of.of {
            Of::Made { head } => head.clone(),
            Of::Entry { entry } => self.entry(*entry)?.head.clone(),
            // The zone says what its answer was before anybody has this.
            Of::Reply { .. } => return None,
        };
        Some(Entry {
            number: self.next(),
            address: of.address.clone(),
            headers: of.headers.clone(),
            head,
            has_body: false,
        })
    }

    /// This became of them. The entries that are gone by it.
    fn takes(&mut self, change: &Change, sizes: &[u64]) -> Vec<u32> {
        let mut out = Vec::new();
        let mut takes_out = |of: &mut Stored, gone: &[u32]| {
            of.entries.retain(|(of, _)| {
                let is_gone = gone.contains(&of.number);
                out.extend(is_gone.then_some(of.number));
                !is_gone
            });
        };
        match change {
            Change::Opens { cache, name } => {
                self.last = self.last.max(*cache);
                self.all.push(Stored {
                    number: *cache,
                    name: name.clone(),
                    entries: Vec::new(),
                });
            }
            Change::Deletes { cache } => {
                let gone = self.all.extract_if(.., |of| of.number == *cache);
                let gone: Vec<Stored> = gone.collect();
                let entries = gone.iter().flat_map(|of| &of.entries);
                out.extend(entries.map(|(of, _)| of.number));
            }
            Change::TakesOut { cache, entries } => {
                if let Some(of) = self.cache(*cache) {
                    takes_out(of, entries);
                }
            }
            Change::Puts {
                cache,
                gone,
                entries,
            } => {
                let last = entries.iter().map(|of| of.number).max();
                self.last = self.last.max(last.unwrap_or(0));
                if let Some(of) = self.cache(*cache) {
                    takes_out(of, gone);
                    let sizes = sizes.iter().copied().chain(std::iter::repeat(0));
                    of.entries.extend(entries.iter().cloned().zip(sizes));
                }
            }
            Change::Ends => self.all.clear(),
        }
        out
    }
}

/// Whether a header that the response's `Vary` names has another value in this request than in the one it answered: "request matches cached item".
fn varies(of: &Entry, asked: &[Header]) -> bool {
    let all = of.head.headers.iter();
    let vary = all.filter(|of| of.name.eq_ignore_ascii_case("vary"));
    let vary: Vec<String> = vary
        .map(|of| String::from_utf8_lossy(&of.value).into_owned())
        .collect();
    let value = |all: &[Header], name: &str| {
        let own = all.iter().filter(|of| of.name.eq_ignore_ascii_case(name));
        let own: Vec<&[u8]> = own.map(|of| &of.value[..]).collect();
        (!own.is_empty()).then(|| own.join(&b", "[..]))
    };
    let mut names = vary.iter().flat_map(|of| of.split(',')).map(str::trim);
    names.any(|name| name == "*" || value(&of.headers, name) != value(asked, name))
}

/// Fetch §2.2.6: whether a page is to know nothing of it.
fn is_opaque(kind: Kind) -> bool {
    matches!(kind, Kind::Opaque | Kind::OpaqueRedirect)
}

/// How many bytes an entry is taken to need.
fn size(of: &Entry, body: &[u8]) -> u64 {
    let headers = of.headers.iter().chain(of.head.headers.iter());
    let headers: usize = headers.map(|of| of.name.len() + of.value.len()).sum();
    let padding = is_opaque(of.head.kind).then(|| random() % PADDING);
    (body.len() + headers + of.address.len()) as u64 + padding.unwrap_or(0)
}

/// An entry as its page may know it.
fn shown(of: &Entry) -> Entry {
    if !is_opaque(of.head.kind) {
        return of.clone();
    }
    let address = match of.head.kind {
        Kind::OpaqueRedirect => of.head.address.clone(),
        _ => Str::cut(""),
    };
    Entry {
        head: Head {
            kind: of.head.kind,
            address,
            redirected: false,
            status: 0,
            status_text: Bytes::new(Vec::new()).expect("none"),
            headers: List::new(Vec::new()).expect("none"),
        },
        has_body: false,
        ..of.clone()
    }
}

fn shown_change(change: Change) -> Change {
    match change {
        Change::Puts {
            cache,
            gone,
            entries,
        } => Change::Puts {
            cache,
            gone,
            entries: List::new(entries.iter().map(shown).collect()).expect("as many as before"),
        },
        change => change,
    }
}

/// A change as a record of the log: how many sizes there are, these, and what it is.
fn logged(change: &Change, sizes: &[u64]) -> Vec<u8> {
    let mut bytes = (sizes.len() as u32).to_le_bytes().to_vec();
    sizes.iter().for_each(|of| bytes.extend(of.to_le_bytes()));
    change.write(&mut bytes);
    bytes
}

/// None where it is no such record.
fn read_logged(of: &[u8]) -> Option<(Change, Vec<u64>)> {
    let (count, mut rest) = of.split_first_chunk()?;
    let mut sizes = Vec::new();
    for _ in 0..u32::from_le_bytes(*count) {
        let (size, behind) = rest.split_first_chunk()?;
        sizes.push(u64::from_le_bytes(*size));
        rest = behind;
    }
    Some((Piece::whole(rest).ok()?, sizes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::Request;
    use apiclient_sandbox::os_crypt::{Keeper, Key};
    use apiclient_sandbox::secret::Secret;

    const KEY: &str = "https://a.test";

    fn key(of: u8) -> StoreKey {
        let secret = |of: u8| Secret::of(&mut Key::from([of; 32]));
        StoreKey {
            key: secret(of),
            keeper: Keeper::File,
            before: Some(secret(of - 1)),
        }
    }

    /// A directory of its own, which goes with it.
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let name = format!("site-store-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            Dir(dir)
        }

        fn disk(&self) -> Disk {
            self.disk_by(Some(key(2)))
        }

        fn disk_by(&self, key: Option<StoreKey>) -> Disk {
            Disk::with(self.0.clone(), key, |_| Ok((1 << 40, 1 << 39)))
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn does(disk: &mut Disk, key: &str, does: Does) -> Kept {
        disk.does(Asks {
            key: key.to_owned(),
            does,
            is_visits: true,
        })
    }

    fn change(disk: &mut Disk, key: &str, act: Does) -> Change {
        match does(disk, key, act) {
            Kept::Done(Done::Changed { change }) => change,
            Kept::Done(done) => panic!("{done:?}"),
            Kept::Body(_) => panic!("a body"),
        }
    }

    fn head(kind: Kind) -> Head {
        Head {
            kind,
            address: Str::cut("https://b.test/x"),
            redirected: false,
            status: 200,
            status_text: Bytes::new(&b"OK"[..]).unwrap(),
            headers: List::new(Vec::new()).unwrap(),
        }
    }

    fn new(address: &str, of: Of, body: Option<&[u8]>) -> New {
        New {
            address: Str::cut(address),
            headers: List::new(Vec::new()).unwrap(),
            of,
            body: body.map(|body| Bytes::new(body).unwrap()),
        }
    }

    fn puts(cache: u32, all: Vec<New>) -> Does {
        let entries = List::new(all).unwrap();
        Does::Puts { cache, entries }
    }

    /// Opens a cache and puts one reply in it for each of these addresses. Their numbers.
    fn filled(disk: &mut Disk, key: &str, all: &[(&str, Kind, &[u8])]) -> (u32, Vec<u32>) {
        let name = Str::cut("v1");
        let Change::Opens { cache, .. } = change(disk, key, Does::Opens { name }) else {
            panic!("it opens");
        };
        let made = |(address, kind, body): &(&str, Kind, &[u8])| {
            new(address, Of::Made { head: head(*kind) }, Some(body))
        };
        let puts = puts(cache, all.iter().map(made).collect());
        let Change::Puts { entries, .. } = change(disk, key, puts) else {
            panic!("it puts");
        };
        (cache, entries.iter().map(|of| of.number).collect())
    }

    fn found(disk: &mut Disk, key: &str) -> Vec<(String, Vec<Entry>)> {
        let Kept::Done(Done::Found { caches }) = does(disk, key, Does::Finds) else {
            panic!("it finds them");
        };
        let one = |of: &Cache| (of.name.to_string(), of.entries.to_vec());
        caches.iter().map(one).collect()
    }

    fn body(disk: &mut Disk, key: &str, entry: u32) -> Option<Vec<u8>> {
        match does(disk, key, Does::Reads { entry }) {
            Kept::Body(body) => body,
            Kept::Done(done) => panic!("{done:?}"),
        }
    }

    /// A commit that puts this under a key of one byte into the store 1, which is new where it has a head.
    fn commit(version: u64, is_new: bool, key: u8, value: &[u8]) -> databases::Commit {
        let name = Bytes::new(&b"s"[..]).unwrap();
        let head = databases::Head {
            name,
            path: databases::Path::None,
            counts: false,
            indexes: List::new(Vec::new()).unwrap(),
        };
        let entry = databases::Entry {
            key: Bytes::new(vec![key]).unwrap(),
            beside: List::new(Vec::new()).unwrap(),
            value: Bytes::new(value).unwrap(),
        };
        let store = databases::Store {
            number: 1,
            head: is_new.then_some(head),
            next: 0,
            is_cleared: false,
            gone: List::new(Vec::new()).unwrap(),
            entries: List::new(vec![entry]).unwrap(),
        };
        databases::Commit {
            version,
            last: 1,
            gone: List::new(Vec::new()).unwrap(),
            stores: List::new(vec![store]).unwrap(),
        }
    }

    /// The version of a database and what it has, by the keys of its one store.
    fn kept(disk: &mut Disk, key: &str, name: &databases::Units) -> (u64, Vec<(u8, Vec<u8>)>) {
        let found = disk.finds_database(key, name).expect("it keeps something");
        let entries = found.stores.iter().flat_map(|of| of.entries.iter());
        let all = entries.map(|of| (of.key[0], of.value.to_vec())).collect();
        (found.version, all)
    }

    #[test]
    fn a_database_is_there_for_the_next_session_up_to_its_last_whole_commit() {
        let dir = Dir::new("databases");
        let (a, b) = (
            Bytes::new(&b"a"[..]).unwrap(),
            Bytes::new(&b"b"[..]).unwrap(),
        );
        let mut disk = dir.disk();
        assert_eq!(kept(&mut disk, KEY, &a), (0, Vec::new()));
        for (name, of) in [
            (&a, commit(1, true, 1, b"one")),
            (&a, commit(1, false, 2, b"two")),
            (&a, commit(3, false, 1, b"three")),
            (&b, commit(1, true, 1, b"other")),
        ] {
            assert_eq!(disk.keeps_database(KEY, name, &of), Came::IsKept);
        }
        let of_a = (3, vec![(1, b"three".to_vec()), (2, b"two".to_vec())]);
        assert_eq!(kept(&mut disk, KEY, &a), of_a);
        // Nor has another site anything of it.
        assert_eq!(kept(&mut disk, "https://b.test", &a), (0, Vec::new()));
        disk.settles();
        let log = dir.0.join("1").join("D1");
        let whole = std::fs::read(&log).unwrap();
        let mut disk = dir.disk();
        assert_eq!(kept(&mut disk, KEY, &a), of_a);
        assert_eq!(
            disk.keeps_database(KEY, &a, &commit(3, false, 3, b"half")),
            Came::IsKept
        );
        let longer = std::fs::read(&log).unwrap();
        std::fs::write(&log, &longer[..longer.len() - 1]).unwrap();
        disk.settles();
        let mut disk = dir.disk();
        assert_eq!(kept(&mut disk, KEY, &a), of_a);
        assert_eq!(std::fs::read(&log).unwrap(), whole);
        let gone = databases::Commit {
            version: 0,
            last: 0,
            gone: List::new(Vec::new()).unwrap(),
            stores: List::new(Vec::new()).unwrap(),
        };
        assert_eq!(disk.keeps_database(KEY, &a, &gone), Came::IsKept);
        assert!(!log.exists());
        let names = |disk: &mut Disk| -> Vec<_> {
            let all = disk.lists_databases(KEY);
            all.into_iter().map(|of| (of.name, of.version)).collect()
        };
        assert_eq!(names(&mut disk), [(b.clone(), 1)]);
        disk.settles();
        assert_eq!(names(&mut dir.disk()), [(b, 1)]);
    }

    /// What stands in the profile is input as any other: a file that somebody changed opens no more, and what it had is gone.
    #[test]
    fn a_database_whose_files_were_changed_is_none() {
        let dir = Dir::new("databases-changed");
        let (a, b) = (
            Bytes::new(&b"a"[..]).unwrap(),
            Bytes::new(&b"b"[..]).unwrap(),
        );
        let mut disk = dir.disk();
        for name in [&a, &b] {
            let of = commit(1, true, 1, b"one");
            assert_eq!(disk.keeps_database(KEY, name, &of), Came::IsKept);
        }
        disk.settles();
        let changes = |file: &str| {
            let path = dir.0.join("1").join(file);
            let mut bytes = std::fs::read(&path).unwrap();
            bytes[9] ^= 1;
            std::fs::write(&path, bytes).unwrap();
        };
        changes("D1");
        let mut disk = dir.disk();
        assert_eq!(disk.lists_databases(KEY).len(), 2);
        assert_eq!(kept(&mut disk, KEY, &a), (0, Vec::new()));
        assert_eq!(kept(&mut disk, KEY, &b), (1, vec![(1, b"one".to_vec())]));
        assert_eq!(disk.lists_databases(KEY).len(), 1);
        assert_eq!(
            disk.keeps_database(KEY, &a, &commit(2, true, 1, b"new")),
            Came::IsKept
        );
        assert_eq!(kept(&mut disk, KEY, &a), (2, vec![(1, b"new".to_vec())]));
        disk.settles();
        changes("Databases");
        let mut disk = dir.disk();
        assert!(disk.lists_databases(KEY).is_empty());
        assert_eq!(kept(&mut disk, KEY, &b), (0, Vec::new()));
    }

    /// The bytes are those of the files, whatever the page says of them, and count for the key that the zone has of its document.
    #[test]
    fn what_a_database_keeps_counts_for_its_site() {
        let dir = Dir::new("databases-room");
        let name = Bytes::new(&b"a"[..]).unwrap();
        // A site may have 60 of 100 MB.
        let mut disk = Disk::with(dir.0.clone(), Some(key(2)), |_| Ok((100 << 20, 90 << 20)));
        let large = vec![7; 20 << 20];
        for (at, came) in [Came::IsKept, Came::IsKept, Came::TooMuch]
            .into_iter()
            .enumerate()
        {
            let of = commit(1, at == 0, at as u8, &large);
            assert_eq!(disk.keeps_database(KEY, &name, &of), came);
        }
        let of = commit(1, true, 1, b"small");
        assert_eq!(
            disk.keeps_database("https://b.test", &name, &of),
            Came::IsKept
        );
    }

    /// A page hears of what it keeps, and of the size of a small disk alone, in whole GiB.
    #[test]
    fn a_page_is_told_no_more_of_the_disk_than_in_chrome() {
        let of = |mb: u64| told_room(mb << 20) >> 30;
        assert_eq!(
            [900, 3500, 4096, 9500, 11 << 10, 252 << 10].map(of),
            [1, 4, 4, 10, 10, 10]
        );
        let dir = Dir::new("databases-weight");
        let mut disk = Disk::with(dir.0.clone(), Some(key(2)), |_| {
            Ok((3500 << 20, 3000 << 20))
        });
        assert_eq!(
            disk.weighs(KEY),
            Weighs {
                room: 4 << 30,
                ..Weighs::NOTHING
            }
        );
        let of = commit(1, true, 1, &[7; 5000]);
        let name = Bytes::new(&b"a"[..]).unwrap();
        assert_eq!(disk.keeps_database(KEY, &name, &of), Came::IsKept);
        let found = disk.weighs(KEY);
        assert!(found.databases > 5000 && found.caches + found.workers == 0);
        assert_eq!(disk.sites[KEY].bytes, found.databases);
    }

    /// So does the file of the names, which is written whole and so has an end of its own.
    #[test]
    fn the_names_of_databases_count_and_are_no_more_than_some() {
        let dir = Dir::new("databases-names");
        let mut disk = dir.disk();
        let of = commit(1, true, 1, b"one");
        let mut kept = 0;
        for at in 0..20 {
            let mut name = vec![at; 1 << 20];
            name[0] = 1;
            let name = Bytes::new(name).unwrap();
            match disk.keeps_database(KEY, &name, &of) {
                Came::IsKept => kept += 1,
                came => assert_eq!(came, Came::TooMuch),
            }
        }
        assert_eq!((kept, disk.lists_databases(KEY).len()), (15, 15));
        assert!(disk.sites[KEY].bytes > 15 << 20);
        let another = Bytes::new(&b"a"[..]).unwrap();
        assert_eq!(disk.keeps_database(KEY, &another, &of), Came::IsKept);
        disk.settles();
        let mut disk = dir.disk();
        assert_eq!(disk.lists_databases(KEY).len(), 16);
        assert!(disk.sites[KEY].bytes > 15 << 20);
    }

    #[test]
    fn a_record_that_is_written_again_and_again_has_the_room_of_a_few() {
        let dir = Dir::new("databases-again");
        let name = Bytes::new(&b"a"[..]).unwrap();
        let mut disk = dir.disk();
        for at in 0..40 {
            let of = commit(1, at == 0, 1, &[at; 100 << 10]);
            assert_eq!(disk.keeps_database(KEY, &name, &of), Came::IsKept);
        }
        let log = dir.0.join("1").join("D1").metadata().unwrap().len();
        assert!(log < 12 * (100 << 10), "{log}");
        assert_eq!(
            kept(&mut disk, KEY, &name),
            (1, vec![(1, vec![39; 100 << 10])])
        );
    }

    #[test]
    fn the_next_session_finds_what_was_kept() {
        let dir = Dir::new("next");
        let mut disk = dir.disk();
        let of = |address| (address, Kind::Basic, &b"one"[..]);
        let (cache, numbers) = filled(
            &mut disk,
            KEY,
            &[of("https://a.test/1"), of("https://a.test/2")],
        );
        let second = new(
            "https://a.test/1#x",
            Of::Made {
                head: head(Kind::Default),
            },
            Some(b"two"),
        );
        let Change::Puts { gone, entries, .. } = change(&mut disk, KEY, puts(cache, vec![second]))
        else {
            panic!("it puts");
        };
        assert_eq!(&gone[..], &numbers[..1]);
        disk.settles();
        // What was written half as the machine went down is no part of it.
        let site = dir.0.join("1");
        let log = std::fs::OpenOptions::new()
            .append(true)
            .open(site.join(CACHES));
        log.unwrap().write_all(&[9, 0, 0, 0, 1]).unwrap();
        std::fs::write(site.join("77"), b"half").unwrap();
        std::fs::create_dir(dir.0.join("5")).unwrap();

        let mut disk = dir.disk();
        let known = found(&mut disk, KEY);
        assert_eq!(known.len(), 1);
        let entries_of: Vec<u32> = known[0].1.iter().map(|of| of.number).collect();
        assert_eq!(
            (&known[0].0[..], entries_of),
            ("v1", vec![numbers[1], entries[0].number])
        );
        assert_eq!(
            body(&mut disk, KEY, entries[0].number).unwrap(),
            b"two".to_vec()
        );
        assert_eq!(body(&mut disk, KEY, numbers[0]), None);
        assert!(!site.join("77").exists() && !dir.0.join("5").exists());
        // The log goes on behind its last whole change.
        let entries = List::new(vec![numbers[1]]).unwrap();
        change(&mut disk, KEY, Does::TakesOut { cache, entries });
        assert_eq!(found(&mut dir.disk(), KEY)[0].1.len(), 1);
    }

    /// Nothing of another key, nothing for a solver's path, and nothing in a cache that is there no more.
    #[test]
    fn who_does_not_have_it_gets_nothing() {
        let dir = Dir::new("others");
        let mut disk = dir.disk();
        let (cache, numbers) = filled(&mut disk, KEY, &[("https://a.test/1", Kind::Basic, b"1")]);
        let other = "https://a.test^https://b.test";
        assert_eq!(found(&mut disk, other), []);
        assert_eq!(body(&mut disk, other, numbers[0]), None);
        let is_apart = |kept| matches!(kept, Kept::Done(Done::Apart));
        assert!(is_apart(does(&mut disk, other, Does::Deletes { cache })));
        assert!(is_apart(disk.does(Asks {
            key: KEY.to_owned(),
            does: Does::Deletes { cache },
            is_visits: false,
        })));
        // The zone's own word of a reply stands in the place of this before it comes here.
        let request = Request(1);
        let by_word = new("https://a.test/2", Of::Reply { request }, Some(b"2"));
        assert!(is_apart(does(&mut disk, KEY, puts(cache, vec![by_word]))));
        change(&mut disk, KEY, Does::Deletes { cache });
        assert!(is_apart(does(&mut disk, KEY, puts(cache, Vec::new()))));
        assert!(!dir.0.join("1").join(numbers[0].to_string()).exists());
        assert_eq!(disk.lists().len(), 1);
        disk.removes(|key| key == KEY);
        disk.settles();
        assert!(!dir.0.join("1").exists());
    }

    /// A page may not know the status or the length of an opaque reply, nor read it.
    #[test]
    fn an_opaque_reply_says_nothing() {
        let dir = Dir::new("opaque");
        let mut disk = dir.disk();
        let (cache, numbers) = filled(&mut disk, KEY, &[("https://b.test/x", Kind::Opaque, b"1")]);
        let known = found(&mut disk, KEY).remove(0).1.remove(0);
        assert_eq!((known.head.status, known.has_body), (0, false));
        assert_eq!(&known.head.address[..], "");
        assert_eq!(body(&mut disk, KEY, numbers[0]), None);
        // It goes from one entry to the next as it is.
        let entry = numbers[0];
        let again = new("https://b.test/y", Of::Entry { entry }, None);
        change(&mut disk, KEY, puts(cache, vec![again]));
        let site = disk.sites.get_mut(KEY).unwrap();
        let kept = &site.caches().all[0].entries[1].0;
        assert_eq!((kept.head.status, kept.has_body), (200, true));
        let number = kept.number.to_string();
        let opened = site.opens(&dir.0.join("1"), &number);
        assert_eq!(opened.unwrap(), b"1");
    }

    /// Nothing of a site can be read in the files, no file stands for another, and each other byte of the log or of a body leaves what stands before.
    #[test]
    fn who_has_the_files_has_nothing() {
        let dir = Dir::new("sealed");
        let mut disk = dir.disk();
        let all = [
            ("https://a.test/1", Kind::Basic, &b"a-secret"[..]),
            ("https://a.test/2", Kind::Basic, b"b-secret"),
        ];
        let (_, numbers) = filled(&mut disk, KEY, &all);
        disk.keeps_workers(KEY, Some(b"w-secret"));
        disk.settles();
        let site = dir.0.join("1");
        assert_eq!(dir.disk().workers(KEY).unwrap(), b"w-secret");
        let [one, two] = [0, 1].map(|at: usize| site.join(numbers[at].to_string()));
        let workers = site.join(WORKERS);
        for file in [
            dir.0.join(SITES),
            site.join(CACHES),
            workers.clone(),
            one.clone(),
        ] {
            let bytes = std::fs::read(&file).unwrap();
            for word in ["a.test", "secret", "v1"] {
                let is_there = bytes.windows(word.len()).any(|of| of == word.as_bytes());
                assert!(!is_there, "{word} in {}", file.display());
            }
        }
        let bytes = std::fs::read(&one).unwrap();
        for at in 0..bytes.len() {
            let mut other = bytes.clone();
            other[at] ^= 1;
            std::fs::write(&one, other).unwrap();
            assert_eq!(body(&mut disk, KEY, numbers[0]), None, "{at}");
        }
        for to in [&one, &workers] {
            std::fs::copy(&two, to).unwrap();
        }
        assert_eq!(body(&mut disk, KEY, numbers[0]), None, "it is another's");
        assert_eq!(disk.workers(KEY), None, "it is another's");
        std::fs::write(&one, &bytes).unwrap();
        assert_eq!(body(&mut disk, KEY, numbers[0]).unwrap(), b"a-secret");
        let log = std::fs::read(site.join(CACHES)).unwrap();
        for at in 0..log.len() {
            let mut other = log.clone();
            other[at] ^= 1;
            std::fs::write(site.join(CACHES), other).unwrap();
            let left = found(&mut dir.disk(), KEY);
            assert!(
                left.iter().all(|(_, entries)| entries.is_empty()),
                "{at}: {left:?}"
            );
        }
    }

    /// Without the key all stays as it is until the person removes all.
    #[test]
    fn what_does_not_open_stays_until_all_goes() {
        let dir = Dir::new("unopened");
        filled(
            &mut dir.disk(),
            KEY,
            &[("https://a.test/1", Kind::Basic, b"1")],
        );
        let sites = std::fs::read(dir.0.join(SITES)).unwrap();
        for other in [None, Some(key(9))] {
            let mut disk = dir.disk_by(other);
            assert!(disk.has_unopened());
            assert_eq!(found(&mut disk, KEY), []);
            for site in [KEY, "https://b.test"] {
                let name = Str::cut("v2");
                let opens = does(&mut disk, site, Does::Opens { name });
                assert!(matches!(opens, Kept::Done(Done::Apart)), "{site}");
                disk.keeps_workers(site, Some(b"w"));
                assert_eq!(disk.workers(site), None, "{site}");
            }
            disk.removes(|_| true);
            disk.settles();
            assert_eq!(std::fs::read(dir.0.join(SITES)).unwrap(), sites);
            assert!(dir.0.join("1").join(CACHES).exists());
        }
        let mut disk = dir.disk();
        let entry = found(&mut disk, KEY).remove(0).1.remove(0);
        assert_eq!(
            body(&mut disk, KEY, entry.number).unwrap(),
            b"1",
            "all is there again"
        );
        drop(disk);
        // That of before opens it, and it is by that of now from then on.
        let mut disk = dir.disk_by(Some(key(3)));
        assert_eq!(found(&mut disk, KEY).len(), 1);
        disk.settles();
        let mut disk = dir.disk_by(Some(key(4)));
        assert_eq!(found(&mut disk, KEY).len(), 1);
        disk.begins_anew(Some(key(2)));
        assert!(!disk.has_unopened() && !dir.0.exists());
        filled(&mut disk, KEY, &[("https://a.test/2", Kind::Basic, b"2")]);
        assert_eq!(found(&mut dir.disk(), KEY).len(), 1);
    }

    #[test]
    fn a_site_has_a_part_of_the_disk() {
        let dir = Dir::new("quota");
        // Of 4000 bytes all sites have 3200, and one has 2400.
        let mut disk = Disk::with(dir.0.clone(), Some(key(2)), |_| Ok((4000, 4000)));
        let body = [0; 1500];
        let of = |address| (address, Kind::Basic, &body[..]);
        filled(&mut disk, KEY, &[of("https://a.test/1")]);
        let name = Str::cut("v2");
        let Change::Opens { cache, .. } = change(&mut disk, KEY, Does::Opens { name }) else {
            panic!("it opens");
        };
        let made = Of::Made {
            head: head(Kind::Basic),
        };
        let more = || {
            puts(
                cache,
                vec![new("https://a.test/2", made.clone(), Some(&body))],
            )
        };
        let is_much = |kept| matches!(kept, Kept::Done(Done::TooMuch));
        assert!(is_much(does(&mut disk, KEY, more())));
        disk.settles();
        // One that nobody was on goes for another, and none that somebody is.
        let mut disk = Disk::with(dir.0.clone(), Some(key(2)), |_| Ok((4000, 4000)));
        for key in ["https://b.test", "https://c.test"] {
            filled(&mut disk, key, &[of("https://b.test/1")]);
        }
        assert!(!disk.sites.contains_key(KEY));
        let name = Str::cut("v1");
        let Change::Opens { cache, .. } = change(&mut disk, "https://d.test", Does::Opens { name })
        else {
            panic!("it opens");
        };
        let more = puts(cache, vec![new("https://d.test/", made, Some(&body))]);
        assert!(is_much(does(&mut disk, "https://d.test", more)));
    }
}
