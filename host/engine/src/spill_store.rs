//! The zone's disk tier: the blobs each engine instance's spill_js.c writes, reads and drops. A blob is opaque
//! bytes the zone never parses, kept as one extent of the instance's own backing file and named by a key the zone
//! mints, so an instance can name only its own blobs; a key it was not given is refused. Every refusal is an
//! answer (key 0, no bytes), never a panic of the zone.
//!
//! The tier is bounded by its budget (DiskTier): what every instance's blobs hold together never exceeds it, and
//! one instance's never exceeds an equal part of it among the live instances, nor an equal part of what the file
//! system could still take, read at the write. A refused write leaves its bytes where they were; the engine then
//! sheds a snapshot its recipe rebuilds, so the budget prices re-execution, never loses work.
//!
//! What the tier holds lives no longer than the instance's process: a sold flow's stub, frozen heap and path
//! constraint segments, and the park document's blocks until the zone reads them out (qjs_park_next). So the
//! backing file is one no path names (platform::anonymous_file), which the OS reclaims however the zone ends.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use apiclient_sandbox::platform::{self, RELEASE_GRANULE};

/// The zone's disk tier budget, shared by every instance's store whichever zone thread serves the instance: the
/// most their blobs may hold together, what they hold now, and how many stores (live instances) share it in each
/// standing, by which the platform's room is shared too (process.rs's room_share). Cloning shares it.
#[derive(Clone, Debug)]
pub struct DiskTier(Arc<TierState>);

#[derive(Debug)]
struct TierState {
    /// The file system directory the backing files are made on.
    dir: PathBuf,
    budget: u64,
    from_setting: bool,
    account: Mutex<Account>,
}

/// What the stores hold together, and how many there are.
#[derive(Debug, Default)]
struct Account {
    held: u64,
    served: usize,
    working: usize,
    resting: usize,
}

impl Account {
    fn count(&mut self, s: Standing) -> &mut usize {
        match s {
            Standing::Served => &mut self.served,
            Standing::Working => &mut self.working,
            Standing::Resting => &mut self.resting,
        }
    }
}

/// How a live instance stands as the platform's room is shared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standing {
    /// It serves the person: a page in view, or the host's own document.
    Served,
    /// It has work to run that no person waits on.
    Working,
    /// It has nothing to run, so it grows no more.
    Resting,
}

/// The default budget given `available` bytes free: the followed Chromium's own default for its HTTP disk cache,
/// also a store whose every entry can be derived again, at 159.0.8154.112 (net/disk_cache/cache_util.cc's
/// PreferredCacheSize for DISK_CACHE off Windows, at its 400 percent): 80% of a small disk, then 80 MiB, 10%,
/// 200 MiB and 1% of what is free as it grows, scaled by four up to a fifth of it, and never past 1280 MiB.
/// A heuristic placeholder, not fitted to any measurement: the person's own setting replaces it (DiskTier::new).
pub fn default_tier_size(available: u64) -> u64 {
    const MIB: u64 = 1 << 20;
    const DEFAULT: u64 = 80 * MIB;
    const PERCENT: u64 = 400;
    let preferred = if available < DEFAULT * 10 / 8 {
        available * 8 / 10
    } else if available < DEFAULT * 10 {
        DEFAULT
    } else if available < DEFAULT * 25 {
        available / 10
    } else if available < DEFAULT * 250 {
        DEFAULT * 5 / 2
    } else {
        available / 100
    };
    let scaled = if preferred < available / 5 {
        (preferred.saturating_mul(PERCENT) / 100).min(available / 5)
    } else {
        preferred
    };
    scaled.min(DEFAULT * PERCENT / 100 * 4)
}

impl DiskTier {
    /// The tier whose backing files are made on the file system holding `dir`, its budget the person's `setting`
    /// in bytes, or default_tier_size of what that file system has free now.
    pub fn new(setting: Option<u64>, dir: PathBuf) -> DiskTier {
        let budget = setting.unwrap_or_else(|| default_tier_size(platform::disk_room(&dir)));
        DiskTier(Arc::new(TierState {
            dir,
            budget,
            from_setting: setting.is_some(),
            account: Mutex::new(Account::default()),
        }))
    }

    /// The most every instance's blobs may hold together.
    pub fn budget(&self) -> u64 {
        self.0.budget
    }

    /// Whether the budget is the person's setting rather than default_tier_size.
    pub fn from_setting(&self) -> bool {
        self.0.from_setting
    }

    /// What every instance's blobs hold now.
    pub fn held(&self) -> u64 {
        self.account().held
    }

    /// How many instances' stores share the tier now.
    pub fn live(&self) -> usize {
        let a = self.account();
        a.served + a.working + a.resting
    }

    /// Into how many parts the platform's room is divided for an instance standing as `s`. Each one served has a part and
    /// the working ones share one between them, so no count of them takes from the page in view. A resting one is granted
    /// what a further working one would be.
    pub fn room_parts(&self, s: Standing) -> u64 {
        let a = self.account();
        let working = a.working + usize::from(s == Standing::Resting);
        let parts = a.served + usize::from(working > 0);
        (match s {
            Standing::Served => parts,
            Standing::Working | Standing::Resting => parts * working.max(1),
        })
        .max(1) as u64
    }

    fn account(&self) -> MutexGuard<'_, Account> {
        self.0
            .account
            .lock()
            .expect("a zone thread panicked holding the disk tier's account, which is fatal before it unwinds")
    }

    /// `len` more bytes held, unless the stores would then hold more than the budget.
    fn take(&self, len: u64) -> bool {
        let mut a = self.account();
        if a.held + len > self.0.budget {
            return false;
        }
        a.held += len;
        true
    }

    fn give(&self, len: u64) {
        let mut a = self.account();
        debug_assert!(
            len <= a.held,
            "a store gave back {len} bytes of the {} the tier holds",
            a.held
        );
        a.held -= len;
    }
}

pub struct SpillStore {
    /// The zone's tier this store's blobs count against.
    tier: DiskTier,
    /// The backing file, made at the first write that needs bytes on disk.
    file: Option<File>,
    /// Each blob's extent, (offset, length), in the backing file.
    blobs: HashMap<u64, (u64, u64)>,
    /// The free extents below `end`, by offset and by (length, offset). Adjacent free extents are one, and none
    /// ends at `end`: a free tail is cut off the file.
    free_at: BTreeMap<u64, u64>,
    free_by_len: BTreeSet<(u64, u64)>,
    /// The backing file's length.
    end: u64,
    next_key: u64,
    held: u64,
    standing: Standing,
    /// Its instance ended, so the tier counts it no more.
    ended: bool,
}

impl SpillStore {
    /// The store of one instance, its blobs counted against `tier`, whose directory its backing file is made in.
    pub fn new(tier: DiskTier, standing: Standing) -> SpillStore {
        *tier.account().count(standing) += 1;
        SpillStore {
            tier,
            file: None,
            blobs: HashMap::new(),
            free_at: BTreeMap::new(),
            free_by_len: BTreeSet::new(),
            end: 0,
            next_key: 1,
            held: 0,
            standing,
            ended: false,
        }
    }

    /// The tier the store's blobs count against.
    pub fn tier(&self) -> &DiskTier {
        &self.tier
    }

    pub fn standing(&self) -> Standing {
        self.standing
    }

    /// The instance stands as `s` from now on.
    pub fn stand(&mut self, s: Standing) {
        debug_assert!(!self.ended, "an ended instance was given a standing");
        let mut a = self.tier.account();
        *a.count(self.standing) -= 1;
        *a.count(s) += 1;
        drop(a);
        self.standing = s;
    }

    /// Bytes the instance has on disk now, across its blobs.
    pub fn held(&self) -> u64 {
        self.held
    }

    /// Stores `blob` and answers its key, or 0 where the tier's budget, the instance's part of it or the disk
    /// refuses it. `live` is how many instances share the tier (DiskTier::live).
    pub fn write(&mut self, blob: &[u8], live: usize) -> u64 {
        let len = blob.len() as u64;
        let live = live.max(1) as u64;
        if self.held + len > self.tier.budget() / live || !self.tier.take(len) {
            return 0;
        }
        let off = if len == 0 {
            0
        } else {
            // A free extent's granules were given back, so a write into one takes blocks as an append does.
            if len > platform::disk_room(&self.tier.0.dir) / live {
                self.tier.give(len);
                return 0;
            }
            let off = match self.free_by_len.range((len, 0)..).next().copied() {
                Some((flen, foff)) => {
                    self.take_free(foff, flen);
                    if flen > len {
                        self.put_free(foff + len, flen - len);
                    }
                    foff
                }
                None => {
                    self.end += len;
                    self.end - len
                }
            };
            let mut f = self.file();
            let wrote = f.seek(SeekFrom::Start(off)).and_then(|_| f.write_all(blob));
            match wrote {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::StorageFull => {
                    self.free(off, len);
                    self.tier.give(len);
                    return 0;
                }
                Err(e) => panic!("the zone could not write a {len}-byte spill blob: {e}"),
            }
            off
        };
        let key = self.next_key;
        self.next_key += 1;
        self.blobs.insert(key, (off, len));
        self.held += len;
        key
    }

    /// `len` bytes at `off` of the blob `key`, or None for a key this instance was not given or a range
    /// past the blob.
    pub fn read(&self, key: u64, off: u64, len: u64) -> Option<Vec<u8>> {
        let &(at, size) = self.blobs.get(&key)?;
        if off.checked_add(len)? > size {
            return None;
        }
        let mut out = vec![0u8; usize::try_from(len).ok()?];
        if len > 0 {
            let mut f = self
                .file
                .as_ref()
                .expect("a blob with bytes lies in the backing file");
            f.seek(SeekFrom::Start(at + off))
                .and_then(|_| f.read_exact(&mut out))
                .unwrap_or_else(|e| panic!("the zone's spill blob {key} cannot be read: {e}"));
        }
        Some(out)
    }

    /// Drops the blob `key` of `len` bytes; false for a key this instance was not given or a wrong length.
    pub fn drop_blob(&mut self, key: u64, len: u64) -> bool {
        match self.blobs.get(&key) {
            Some(&(off, l)) if l == len => {
                self.blobs.remove(&key);
                self.held -= len;
                self.tier.give(len);
                if len > 0 {
                    self.free(off, len);
                }
                true
            }
            _ => false,
        }
    }

    /// Forgets every blob and closes the backing file, which the OS then reclaims; the store being replaced gives
    /// its bytes back to the tier as it drops.
    pub fn clear(&mut self) {
        *self = SpillStore::new(self.tier.clone(), self.standing);
    }

    /// The instance ended: its blobs are gone, and it is no live instance of the tier's count.
    pub fn end(&mut self) {
        self.clear();
        self.ended = true;
        *self.tier.account().count(self.standing) -= 1;
    }

    fn file(&mut self) -> &File {
        let dir: &Path = &self.tier.0.dir;
        self.file.get_or_insert_with(|| {
            platform::anonymous_file(dir).unwrap_or_else(|e| {
                panic!(
                    "the zone's spill file cannot be made in {}: {e}",
                    dir.display()
                )
            })
        })
    }

    fn take_free(&mut self, off: u64, len: u64) {
        let had = self.free_at.remove(&off) == Some(len) && self.free_by_len.remove(&(len, off));
        debug_assert!(had, "the free extent {len} at {off} is not in both indexes");
    }

    fn put_free(&mut self, off: u64, len: u64) {
        debug_assert!(
            len > 0 && off + len < self.end,
            "a free extent {len} at {off} is empty or reaches the file's end {}",
            self.end
        );
        self.free_at.insert(off, len);
        self.free_by_len.insert((len, off));
    }

    /// The extent `len` at `off` freed: joined to its free neighbours, cut off the file where it ends at the
    /// end, and otherwise its whole granules given back to the file system.
    fn free(&mut self, off: u64, len: u64) {
        let (mut s, mut e) = (off, off + len);
        if let Some((&poff, &plen)) = self.free_at.range(..off).next_back() {
            debug_assert!(
                poff + plen <= off,
                "free extents overlap a freed blob at {off}"
            );
            if poff + plen == off {
                self.take_free(poff, plen);
                s = poff;
            }
        }
        if let Some(&nlen) = self.free_at.get(&e) {
            self.take_free(e, nlen);
            e += nlen;
        }
        let f = self
            .file
            .as_ref()
            .expect("a freed extent lies in the backing file");
        if e == self.end {
            f.set_len(s)
                .unwrap_or_else(|err| panic!("the zone's spill file cannot be cut to {s}: {err}"));
            self.end = s;
            return;
        }
        // Only the granules this blob touched: the rest of the joined extent was given back when it was freed.
        let lo = (off / RELEASE_GRANULE * RELEASE_GRANULE).max(s.next_multiple_of(RELEASE_GRANULE));
        let hi = (off + len)
            .next_multiple_of(RELEASE_GRANULE)
            .min(e / RELEASE_GRANULE * RELEASE_GRANULE);
        if lo < hi {
            platform::release_range(f, lo, hi - lo).unwrap_or_else(|err| {
                panic!(
                    "the zone's spill file cannot give back {} bytes at {lo}: {err}",
                    hi - lo
                )
            });
        }
        self.put_free(s, e - s);
    }
}

impl Drop for SpillStore {
    fn drop(&mut self) {
        self.tier.give(self.held);
        if !self.ended {
            *self.tier.account().count(self.standing) -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{DiskTier, SpillStore, Standing, default_tier_size};
    use std::path::PathBuf;

    /// A new, empty directory of this test's own under the system's temporary directory.
    fn fresh_dir(name: &str) -> PathBuf {
        let mut r = [0u8; 8];
        apiclient_sandbox::platform::fill_random(&mut r);
        let d = std::env::temp_dir().join(format!(
            "apiclient-spill-test-{name}-{}",
            u64::from_le_bytes(r)
        ));
        std::fs::create_dir(&d).expect("the test's directory is made");
        d
    }

    #[test]
    fn extents_are_reused_joined_and_cut() {
        let dir = fresh_dir("extents");
        let mut s = SpillStore::new(
            DiskTier::new(Some(u64::MAX), dir.clone()),
            Standing::Working,
        );
        let blob = |n: usize, b: u8| vec![b; n];
        let a = s.write(&blob(10_000, 1), 1);
        let b = s.write(&blob(20_000, 2), 1);
        let c = s.write(&blob(5_000, 3), 1);
        let empty = s.write(&[], 1);
        assert!(a != 0 && b != 0 && c != 0 && empty != 0);
        assert_eq!(s.end, 35_000);
        assert!(s.drop_blob(b, 20_000));
        assert_eq!(s.free_at.len(), 1, "the middle extent is free");
        let d = s.write(&blob(15_000, 4), 1);
        assert_eq!(
            s.blobs[&d],
            (10_000, 15_000),
            "the best fit takes the freed middle"
        );
        assert_eq!(s.end, 35_000, "a fitting write does not grow the file");
        assert!(s.drop_blob(a, 10_000) && s.drop_blob(d, 15_000));
        assert_eq!(
            s.free_at.iter().next(),
            Some((&0, &30_000)),
            "neighbours join"
        );
        assert_eq!(s.free_at.len(), 1);
        assert_eq!(s.read(c, 1_000, 3).as_deref(), Some(&[3u8, 3, 3][..]));
        assert_eq!(s.read(empty, 0, 0).as_deref(), Some(&[][..]));
        assert_eq!(
            s.read(c, 4_999, 2),
            None,
            "a range past the blob is refused"
        );
        assert!(!s.drop_blob(c, 4_999), "a wrong length is refused");
        assert!(s.drop_blob(c, 5_000));
        assert_eq!(
            (s.end, s.free_at.len()),
            (0, 0),
            "a free tail is cut off the file"
        );
        assert_eq!(s.held(), 0);
        s.clear();
        std::fs::remove_dir(&dir).expect("the store named nothing in its directory");
    }

    /// Random writes, reads and drops of sizes across the release granule against a map of what each key holds:
    /// every live blob reads back its own bytes after every operation, so no reuse, join, cut or release reaches a
    /// live extent, and the file never outgrows the live bytes by more than its free extents.
    #[test]
    fn blobs_read_back_through_reuse_and_release() {
        let dir = fresh_dir("model");
        let mut s = SpillStore::new(
            DiskTier::new(Some(u64::MAX), dir.clone()),
            Standing::Working,
        );
        let mut live: Vec<(u64, Vec<u8>)> = Vec::new();
        let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for step in 0..4000u32 {
            let r = next();
            if live.is_empty() || r % 3 != 0 {
                let len = [0, 1, 100, 4095, 4096, 4097, 9000, 70_000][(r >> 8) as usize % 8];
                let blob: Vec<u8> = (0..len).map(|i| (i as u32 ^ step) as u8 | 1).collect();
                let key = s.write(&blob, 1);
                assert_ne!(key, 0);
                live.push((key, blob));
            } else {
                let (key, blob) = live.swap_remove((r >> 8) as usize % live.len());
                assert!(s.drop_blob(key, blob.len() as u64));
            }
            if step % 97 == 0 {
                for (key, blob) in &live {
                    assert_eq!(
                        s.read(*key, 0, blob.len() as u64).as_deref(),
                        Some(&blob[..]),
                        "step {step}"
                    );
                }
                let free: u64 = s.free_at.values().sum();
                assert_eq!(
                    s.end,
                    s.held() + free,
                    "the file is the live and the free extents"
                );
            }
        }
        for (key, blob) in live.drain(..) {
            assert!(s.drop_blob(key, blob.len() as u64));
        }
        assert_eq!((s.end, s.held(), s.free_at.len()), (0, 0, 0));
        s.clear();
        std::fs::remove_dir(&dir).expect("the store named nothing in its directory");
    }

    /// Two instances' stores over one tier: each is held to its part of the budget among the live instances, the
    /// two together to the budget when the count of live instances moves, and a dropped store gives its bytes back.
    #[test]
    fn the_tier_bounds_every_store_together() {
        let dir = fresh_dir("tier");
        let tier = DiskTier::new(Some(100_000), dir.clone());
        let mut a = SpillStore::new(tier.clone(), Standing::Working);
        let mut b = SpillStore::new(tier.clone(), Standing::Working);
        assert_ne!(
            a.write(&[1; 90_000], 1),
            0,
            "alone, an instance may take the whole budget"
        );
        assert_eq!(
            a.write(&[1; 20_000], 1),
            0,
            "past the budget, the write is refused"
        );
        assert_eq!(
            b.write(&[2; 20_000], 2),
            0,
            "the tier holds 90 000 of 100 000: a 20 000-byte write is refused"
        );
        assert_ne!(
            b.write(&[2; 10_000], 2),
            0,
            "the rest of the budget is within the second instance's part"
        );
        assert_eq!(tier.held(), 100_000);
        let c = SpillStore::new(tier.clone(), Standing::Working);
        assert_eq!(tier.live(), 3, "each store is a live instance");
        drop(c);
        drop(a);
        assert_eq!(tier.live(), 1, "a dropped store is no longer counted");
        assert_eq!(tier.held(), 10_000, "a dropped store gives its bytes back");
        assert_eq!(
            b.write(&[2; 45_000], 2),
            0,
            "an instance's part of the budget is half among two"
        );
        assert_ne!(b.write(&[2; 40_000], 2), 0);
        b.clear();
        assert_eq!(tier.held(), 0, "a cleared store gives its bytes back");
        assert!(tier.from_setting() && tier.budget() == 100_000);
        drop(b);
        std::fs::remove_dir(&dir).expect("the store named nothing in its directory");
    }

    /// The default budget over the bands of the followed Chromium's disk cache sizing, and its cap.
    #[test]
    fn the_default_budget_is_bounded() {
        const MIB: u64 = 1 << 20;
        assert_eq!(default_tier_size(50 * MIB), 40 * MIB, "80% of a small disk");
        assert_eq!(
            default_tier_size(200 * MIB),
            80 * MIB,
            "the default where four times it exceeds a fifth"
        );
        assert_eq!(
            default_tier_size(500 * MIB),
            100 * MIB,
            "four times the default, up to a fifth"
        );
        assert_eq!(
            default_tier_size(1000 * MIB),
            200 * MIB,
            "a fifth, where four times a tenth exceeds it"
        );
        assert_eq!(
            default_tier_size(10_000 * MIB),
            800 * MIB,
            "four times 2.5 of the default"
        );
        assert_eq!(
            default_tier_size(u64::MAX / 1000),
            1280 * MIB,
            "never past four times the scaled default"
        );
        assert_eq!(default_tier_size(u64::MAX), 1280 * MIB);
    }

    /// Set in the child this test starts: the directory its store's file is made on.
    const CHILD: &str = "APICLIENT_SPILL_KILL_CHILD";

    /// A process holding a store with blobs on disk is killed, and nothing of its tier is left in the directory
    /// the file was made on; a file the same process made under a name, the invented control, is left.
    #[test]
    fn killed_holder_leaves_nothing() {
        if let Some(dir) = std::env::var_os(CHILD) {
            let dir = PathBuf::from(dir);
            let mut s = SpillStore::new(
                DiskTier::new(Some(u64::MAX), dir.clone()),
                Standing::Working,
            );
            for b in 0..3u8 {
                assert_ne!(s.write(&vec![b; 1 << 20], 1), 0);
            }
            std::fs::write(dir.join("named"), b"x").expect("the control file is written");
            println!("ready");
            std::io::Write::flush(&mut std::io::stdout()).expect("stdout flushes");
            std::io::Read::read(&mut std::io::stdin(), &mut [0u8; 1]).expect("stdin is read");
            unreachable!("the parent kills this process before it writes to its stdin");
        }
        let dir = fresh_dir("kill");
        let mut child =
            std::process::Command::new(std::env::current_exe().expect("the test's path"))
                .args([
                    "--exact",
                    "spill_store::tests::killed_holder_leaves_nothing",
                    "--nocapture",
                ])
                .env(CHILD, &dir)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .expect("the child starts");
        let mut out = std::io::BufReader::new(child.stdout.take().expect("piped stdout"));
        let mut line = String::new();
        while !line.contains("ready") {
            line.clear();
            assert_ne!(
                std::io::BufRead::read_line(&mut out, &mut line).expect("the child's stdout reads"),
                0,
                "the child ended before it held its blobs"
            );
        }
        // The positive control: the child holds a file on `dir`'s file system with the blobs' bytes in it.
        #[cfg(target_os = "linux")]
        {
            let sizes: Vec<u64> = std::fs::read_dir(format!("/proc/{}/fd", child.id()))
                .expect("the child's descriptors are listed")
                .filter_map(|e| {
                    let fd = e.ok()?.path();
                    let to = std::fs::read_link(&fd).ok()?;
                    to.starts_with(&dir).then(|| {
                        std::fs::metadata(&fd)
                            .expect("an open file's size reads")
                            .len()
                    })
                })
                .collect();
            assert_eq!(
                sizes,
                vec![3 << 20],
                "the child's files open in the directory"
            );
        }
        child.kill().expect("the child is killed");
        child.wait().expect("the child is reaped");
        let mut left: Vec<_> = std::fs::read_dir(&dir)
            .expect("the directory is listed")
            .map(|e| e.expect("an entry reads").file_name())
            .collect();
        left.sort();
        assert_eq!(
            left,
            vec![std::ffi::OsString::from("named")],
            "only the named control is left"
        );
        std::fs::remove_dir_all(&dir).expect("the test's directory is removed");
    }

    /// The room's division: the pages in view first, the working instances one part together, the resting ones none.
    #[test]
    fn the_room_is_shared_by_standing() {
        let dir = fresh_dir("standing");
        let tier = DiskTier::new(Some(100_000), dir.clone());
        let page = SpillStore::new(tier.clone(), Standing::Served);
        assert_eq!(
            tier.room_parts(Standing::Served),
            1,
            "alone, the page has it all"
        );
        let mut behind: Vec<SpillStore> = (0..6)
            .map(|_| SpillStore::new(tier.clone(), Standing::Working))
            .collect();
        assert_eq!(
            tier.room_parts(Standing::Served),
            2,
            "six behind it take one part"
        );
        assert_eq!(tier.room_parts(Standing::Working), 12);
        for x in &mut behind[1..] {
            x.stand(Standing::Resting);
        }
        assert_eq!(
            tier.room_parts(Standing::Working),
            2,
            "those with nothing to run take none"
        );
        behind[0].end();
        assert_eq!(tier.room_parts(Standing::Served), 1);
        assert_eq!(tier.live(), 6, "an ended one is no longer counted");
        drop(behind);
        drop(page);
        assert_eq!(tier.live(), 0);
        std::fs::remove_dir(&dir).expect("the store named nothing in its directory");
    }
}
