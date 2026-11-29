//! The zone's disk tier for one engine instance: the blobs its spill_js.c writes, reads and drops. A blob is
//! opaque bytes the zone never parses, kept as one extent of the instance's own backing file and named by a key
//! the zone mints, so an instance can name only its own blobs; a key it was not given is refused. Each write is
//! held to the instance's disk share: an equal part, among the live engine instances, of what the file system
//! could still take, read at the write, or the share a test states, whichever is less. Every refusal is an answer
//! (key 0, no bytes), never a panic of the zone.
//!
//! What the tier holds lives no longer than the instance's process: a sold flow's stub, frozen heap and path
//! constraint segments, and the park document's blocks until the zone reads them out (qjs_park_next). So the
//! backing file is one no path names (platform::anonymous_file), which the OS reclaims however the zone ends.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use apiclient_sandbox::platform::{self, RELEASE_GRANULE};

pub struct SpillStore {
    /// A directory of the file system the backing file is made on.
    dir: PathBuf,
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
    /// A test input: the most this instance's blobs may hold together, None in the product.
    share: Option<u64>,
}

impl SpillStore {
    /// The store of one instance, whose backing file is made on the file system holding `dir`.
    pub fn new(dir: PathBuf, share: Option<u64>) -> SpillStore {
        SpillStore {
            dir,
            file: None,
            blobs: HashMap::new(),
            free_at: BTreeMap::new(),
            free_by_len: BTreeSet::new(),
            end: 0,
            next_key: 1,
            held: 0,
            share,
        }
    }

    /// Bytes the instance has on disk now, across its blobs.
    pub fn held(&self) -> u64 {
        self.held
    }

    /// Stores `blob` and answers its key, or 0 where the instance's share or the disk refuses it. `live` is how
    /// many engine instances share the disk.
    pub fn write(&mut self, blob: &[u8], live: usize) -> u64 {
        let len = blob.len() as u64;
        if self.share.is_some_and(|s| self.held + len > s) {
            return 0;
        }
        let off = if len == 0 {
            0
        } else {
            // A free extent's granules were given back, so a write into one takes blocks as an append does.
            if len > platform::disk_room(&self.dir) / live.max(1) as u64 {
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
                if len > 0 {
                    self.free(off, len);
                }
                true
            }
            _ => false,
        }
    }

    /// Forgets every blob and closes the backing file, which the OS then reclaims.
    pub fn clear(&mut self) {
        *self = SpillStore::new(std::mem::take(&mut self.dir), self.share);
    }

    fn file(&mut self) -> &File {
        let dir = &self.dir;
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

#[cfg(test)]
mod tests {
    use super::SpillStore;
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
        let mut s = SpillStore::new(dir.clone(), None);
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
        let mut s = SpillStore::new(dir.clone(), None);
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

    /// Set in the child this test starts: the directory its store's file is made on.
    const CHILD: &str = "APICLIENT_SPILL_KILL_CHILD";

    /// A process holding a store with blobs on disk is killed, and nothing of its tier is left in the directory
    /// the file was made on; a file the same process made under a name, the invented control, is left.
    #[test]
    fn killed_holder_leaves_nothing() {
        if let Some(dir) = std::env::var_os(CHILD) {
            let dir = PathBuf::from(dir);
            let mut s = SpillStore::new(dir.clone(), None);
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
}
