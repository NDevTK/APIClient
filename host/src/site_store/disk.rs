//! The files of a site store. `Sites` has a line for each storage key: its number, when it was used last, how many bytes it takes, and the key. The
//! directory of that number has `Caches`, a log of what became of the caches, the body of each entry in a file named by the number of that, and
//! `Workers`, the registrations of service workers as they are.
//! No name is of a site's own making. What a crash left half written is gone at the next start: the end of a log, and files that no line names.

use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use apiclient_messages::caches::{Cache, Change, Does, Done, Entry, Head, Kind, New, Of};
use apiclient_messages::{Bytes, Field, List, Piece, Str};
use apiclient_net_stack::json_object;
use apiclient_sandbox::platform;

use super::{Asks, Kept};
use crate::solving::random;

const MAGIC: &str = "apiclient-site-storage/1";
const SITES: &str = "Sites";
const CACHES: &str = "Caches";
const WORKERS: &str = "Workers";

/// `kPaddingRange` of Chromium's padding_key.cc: how much more a reply may seem to take of which the site is not to know the size.
const PADDING: u64 = 14431 * 1024;

pub struct Disk {
    dir: PathBuf,
    sites: BTreeMap<String, Site>,
    /// How many bytes the disk has in all and free: `platform::disk`.
    room: fn(&Path) -> std::io::Result<(u64, u64)>,
    /// Whether `Sites` says something else than `sites`.
    is_behind: bool,
}

struct Site {
    /// The name of its directory.
    number: u32,
    /// In seconds since 1970.
    used: u64,
    bytes: u64,
    /// None until something is asked of it in this session.
    caches: Option<Caches>,
    /// How many of the bytes the registrations take, once that is read.
    workers: u64,
}

#[derive(Default)]
struct Caches {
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

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |now| now.as_secs())
}

/// Says that a file could not be read or written.
fn says(what: &str, why: &std::io::Error) {
    eprintln!(
        "[host] @SITESTORAGE {}",
        json_object!("what": what, "why": why.to_string())
    );
}

impl Disk {
    pub fn at(dir: PathBuf) -> Disk {
        Disk::with(dir, platform::disk)
    }

    fn with(dir: PathBuf, room: fn(&Path) -> std::io::Result<(u64, u64)>) -> Disk {
        let text = std::fs::read_to_string(dir.join(SITES)).unwrap_or_default();
        let mut lines = text.lines();
        let is_ours = lines.next() == Some(MAGIC);
        let sites: BTreeMap<String, Site> = lines.filter(|_| is_ours).filter_map(site).collect();
        let known: HashSet<String> = sites.values().map(|of| of.number.to_string()).collect();
        for of in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = of.file_name().to_string_lossy().into_owned();
            // A directory of ours has a number for its name.
            if name.parse::<u32>().is_ok() && !known.contains(&name) {
                let _ = std::fs::remove_dir_all(of.path());
            }
        }
        Disk {
            dir,
            sites,
            room,
            is_behind: false,
        }
    }

    /// Nothing is asked for now: the list of the sites is written, over the old one by a rename.
    pub fn settles(&mut self) {
        if !std::mem::take(&mut self.is_behind) {
            return;
        }
        let mut text = format!("{MAGIC}\n");
        for (key, of) in &self.sites {
            text += &format!("{} {} {} {key}\n", of.number, of.used, of.bytes);
        }
        let to = self.dir.join(SITES);
        let new = self.dir.join("Sites.new");
        let written = std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, &to));
        if let Err(why) = written {
            says("the list of the sites", &why);
        }
    }

    /// The person takes all of it away.
    pub fn clears(&mut self) {
        for key in Vec::from_iter(self.sites.keys().cloned()) {
            self.removes(&key);
        }
    }

    fn removes(&mut self, key: &str) {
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

    /// The caches of a key, or none where it keeps nothing.
    fn known(&mut self, key: &str) -> Option<(PathBuf, &mut Site)> {
        let site = self.sites.get_mut(key)?;
        let dir = self.dir.join(site.number.to_string());
        if site.caches.is_none() {
            let caches = Caches::read(&dir);
            let workers = std::fs::metadata(dir.join(WORKERS));
            site.workers = workers.map_or(0, |of| of.len());
            (site.used, site.bytes) = (now(), caches.bytes() + site.workers);
            site.caches = Some(caches);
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
        std::fs::read(dir.join(entry.number.to_string())).ok()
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

    /// A site that keeps nothing yet has a place for it.
    fn adds(&mut self, key: &str) -> std::io::Result<()> {
        let numbers: HashSet<u32> = self.sites.values().map(|of| of.number).collect();
        let number = (1..)
            .find(|of| !numbers.contains(of))
            .expect("a free number");
        let site = Site {
            number,
            used: now(),
            bytes: 0,
            caches: Some(Caches::default()),
            workers: 0,
        };
        std::fs::create_dir_all(self.dir.join(number.to_string()))?;
        self.sites.insert(key.to_owned(), site);
        self.is_behind = true;
        // Before anything stands in it, which the next start would take for one that nobody has.
        self.settles();
        Ok(())
    }

    /// All of the reply that this entry has.
    pub fn reply(&mut self, key: &str, entry: u32) -> Option<(Head, Vec<u8>)> {
        let (dir, site) = self.known(key)?;
        let entry = site.caches().entry(entry)?;
        let body = match entry.has_body {
            true => std::fs::read(dir.join(entry.number.to_string())).ok()?,
            false => Vec::new(),
        };
        Some((entry.head.clone(), body))
    }

    pub fn workers(&mut self, key: &str) -> Option<Vec<u8>> {
        let (dir, _) = self.known(key)?;
        std::fs::read(dir.join(WORKERS)).ok()
    }

    /// Writes them over the old ones by a rename. More than the site may keep is none of what the next session finds.
    pub fn keeps_workers(&mut self, key: &str, bytes: Option<&[u8]>) {
        let written = self.writes_workers(key, bytes);
        if let Err(why) = written {
            says("the service workers of a site", &why);
        }
    }

    fn writes_workers(&mut self, key: &str, bytes: Option<&[u8]>) -> std::io::Result<()> {
        if self.known(key).is_none() {
            if bytes.is_none() {
                return Ok(());
            }
            self.adds(key)?;
        }
        let size = bytes.map_or(0, |bytes| bytes.len() as u64);
        let has_room = size <= self.sites[key].workers || self.has_room(key, size)?;
        let (dir, site) = self.known(key).expect("it is there now");
        let to = dir.join(WORKERS);
        match bytes.filter(|_| has_room) {
            Some(bytes) => {
                let new = dir.join("Workers.new");
                std::fs::write(&new, bytes)?;
                std::fs::rename(&new, &to)?;
                site.workers = size;
            }
            None => {
                if site.workers > 0 {
                    std::fs::remove_file(&to)?;
                }
                site.workers = 0;
            }
        }
        site.bytes = site.caches().bytes() + site.workers;
        self.is_behind = true;
        Ok(())
    }

    fn changes(&mut self, key: &str, does: Does) -> std::io::Result<Done> {
        if self.known(key).is_none() {
            if !matches!(does, Does::Opens { .. }) {
                return Ok(Done::Apart);
            }
            self.adds(key)?;
        }
        let (dir, site) = self.known(key).expect("it is there now");
        let caches = site.caches();
        let mut bodies = Vec::new();
        let mut sizes = Vec::new();
        let change = match does {
            Does::Opens { name } => {
                let known = caches.all.iter().find(|of| of.name == name);
                if let Some(known) = known {
                    let cache = known.number;
                    let change = Change::Opens { cache, name };
                    return Ok(Done::Changed { change });
                }
                let cache = caches.next();
                Change::Opens { cache, name }
            }
            Does::Deletes { cache } if caches.cache(cache).is_some() => Change::Deletes { cache },
            Does::TakesOut { cache, entries } if caches.cache(cache).is_some() => {
                Change::TakesOut { cache, entries }
            }
            Does::Puts { cache, entries } if caches.cache(cache).is_some() => {
                let mut new = Vec::new();
                let mut gone = Vec::new();
                for of in entries.iter() {
                    let Some(mut entry) = caches.made(of) else {
                        return Ok(Done::Apart);
                    };
                    let body = match (&of.of, &of.body) {
                        // A page has no body of an opaque one.
                        (Of::Entry { entry }, None) => {
                            std::fs::read(dir.join(entry.to_string())).ok()
                        }
                        (_, body) => body.as_ref().map(|body| body.to_vec()),
                    };
                    entry.has_body = body.is_some();
                    gone.extend(caches.same(cache, &entry.address));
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
        for (number, body) in bodies {
            if let Some(body) = body {
                std::fs::write(dir.join(number.to_string()), body)?;
            }
        }
        let mut log = std::fs::OpenOptions::new();
        let mut log = log.create(true).append(true).open(dir.join(CACHES))?;
        log.write_all(&logged(&change, &sizes))?;
        let (_, site) = self.known(key).expect("it is there");
        let gone = site.caches().takes(&change, &sizes);
        site.bytes = site.caches().bytes() + site.workers;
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
            self.removes(&oldest);
        }
    }
}

/// A line of `Sites`.
fn site(line: &str) -> Option<(String, Site)> {
    let mut words = line.splitn(4, ' ');
    let mut number = || words.next()?.parse::<u64>().ok();
    let site = Site {
        number: number()?.try_into().ok()?,
        used: number()?,
        bytes: number()?,
        caches: None,
        workers: 0,
    };
    Some((words.next()?.to_owned(), site))
}

impl Site {
    fn caches(&mut self) -> &mut Caches {
        self.caches.as_mut().expect("`known` read it")
    }
}

impl Caches {
    /// Those that the log of a directory says. Its files that no entry has are taken away.
    fn read(dir: &Path) -> Caches {
        let mut caches = Caches::default();
        let bytes = std::fs::read(dir.join(CACHES)).unwrap_or_default();
        let mut rest = &bytes[..];
        while let Some((change, sizes, behind)) = read_logged(rest) {
            caches.takes(&change, &sizes);
            rest = behind;
        }
        if !rest.is_empty() {
            // What comes next would stand behind something that nobody can read.
            let whole = bytes.len() - rest.len();
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(dir.join(CACHES));
            if let Err(why) = file.and_then(|file| file.set_len(whole as u64)) {
                says("the end of a log", &why);
            }
        }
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

/// A change as the log has it: how many bytes it takes, how many sizes there are, these, and what it is.
fn logged(change: &Change, sizes: &[u64]) -> Vec<u8> {
    let mut bytes = (sizes.len() as u32).to_le_bytes().to_vec();
    sizes.iter().for_each(|of| bytes.extend(of.to_le_bytes()));
    change.write(&mut bytes);
    let mut all = (bytes.len() as u32).to_le_bytes().to_vec();
    all.extend(bytes);
    all
}

/// The first change of a log, and what is behind it. None at its end, or where that was not written whole.
fn read_logged(log: &[u8]) -> Option<(Change, Vec<u64>, &[u8])> {
    let number = |bytes: &[u8; 4]| u32::from_le_bytes(*bytes) as usize;
    let (length, rest) = log.split_first_chunk()?;
    let (mut of, behind) = rest.split_at_checked(number(length))?;
    let (count, rest) = of.split_first_chunk()?;
    of = rest;
    let mut sizes = Vec::new();
    for _ in 0..number(count) {
        let (size, rest) = of.split_first_chunk()?;
        sizes.push(u64::from_le_bytes(*size));
        of = rest;
    }
    Some((Piece::whole(of).ok()?, sizes, behind))
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::Request;

    const KEY: &str = "https://a.test";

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
            Disk::with(self.0.clone(), |_| Ok((1 << 40, 1 << 39)))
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
        disk.clears();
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
        let file = dir.0.join("1").join(kept.number.to_string());
        assert_eq!(std::fs::read(file).unwrap(), b"1");
    }

    #[test]
    fn a_site_has_a_part_of_the_disk() {
        let dir = Dir::new("quota");
        // Of 4000 bytes all sites have 3200, and one has 2400.
        let mut disk = Disk::with(dir.0.clone(), |_| Ok((4000, 4000)));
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
        let mut disk = Disk::with(dir.0.clone(), |_| Ok((4000, 4000)));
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
