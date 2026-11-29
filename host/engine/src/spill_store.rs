//! The zone's disk tier for one engine instance: the blobs its spill_js.c writes, reads and drops. A blob is
//! opaque bytes the zone never parses, kept as one file under the instance's own directory and named by a key
//! the zone mints, so an instance can name only its own blobs; a key it was not given is refused. Each write is
//! held to the instance's disk share: an equal part, among the live engine instances, of what the spill
//! directory's file system could still take, read at the write, or the share a test states, whichever is less.
//! Every refusal is an answer (key 0, no bytes), never a panic of the zone.

use std::collections::HashMap;
use std::path::PathBuf;

pub struct SpillStore {
    dir: PathBuf,
    blobs: HashMap<u64, u64>,
    next_key: u64,
    held: u64,
    /// A test input: the most this instance's blobs may hold together, None in the product.
    share: Option<u64>,
}

impl SpillStore {
    /// The store of one instance, its directory `dir` (made at the first write, removed with the store).
    pub fn new(dir: PathBuf, share: Option<u64>) -> SpillStore {
        SpillStore {
            dir,
            blobs: HashMap::new(),
            next_key: 1,
            held: 0,
            share,
        }
    }

    fn path(&self, key: u64) -> PathBuf {
        self.dir.join(format!("{key:016x}"))
    }

    /// Bytes the instance has on disk now, across its blobs.
    pub fn held(&self) -> u64 {
        self.held
    }

    /// Stores `blob` and answers its key, or 0 where the instance's share refuses it. `live` is how many
    /// engine instances share the disk.
    pub fn write(&mut self, blob: &[u8], live: usize) -> u64 {
        let len = blob.len() as u64;
        std::fs::create_dir_all(&self.dir).unwrap_or_else(|e| {
            panic!(
                "the zone's spill directory {} cannot be made: {e}",
                self.dir.display()
            )
        });
        let room = apiclient_sandbox::platform::disk_room(&self.dir) / live.max(1) as u64;
        if len > room || self.share.is_some_and(|s| self.held + len > s) {
            return 0;
        }
        let key = self.next_key;
        self.next_key += 1;
        std::fs::write(self.path(key), blob).unwrap_or_else(|e| {
            panic!(
                "the zone could not write a spill blob under {}: {e}",
                self.dir.display()
            )
        });
        self.blobs.insert(key, len);
        self.held += len;
        key
    }

    /// `len` bytes at `off` of the blob `key`, or None for a key this instance was not given or a range
    /// past the blob.
    pub fn read(&self, key: u64, off: u64, len: u64) -> Option<Vec<u8>> {
        let size = *self.blobs.get(&key)?;
        if off.checked_add(len)? > size {
            return None;
        }
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(self.path(key))
            .unwrap_or_else(|e| panic!("the zone's spill blob {key} cannot be opened: {e}"));
        f.seek(SeekFrom::Start(off))
            .unwrap_or_else(|e| panic!("the zone's spill blob {key} cannot be sought: {e}"));
        let mut out = vec![0u8; usize::try_from(len).ok()?];
        f.read_exact(&mut out)
            .unwrap_or_else(|e| panic!("the zone's spill blob {key} cannot be read: {e}"));
        Some(out)
    }

    /// Drops the blob `key` of `len` bytes; false for a key this instance was not given or a wrong length.
    pub fn drop_blob(&mut self, key: u64, len: u64) -> bool {
        if self.blobs.get(&key) != Some(&len) {
            return false;
        }
        self.blobs.remove(&key);
        self.held -= len;
        std::fs::remove_file(self.path(key))
            .unwrap_or_else(|e| panic!("the zone's spill blob {key} cannot be removed: {e}"));
        true
    }
}

impl SpillStore {
    /// Forgets every blob and removes the instance's directory: its tier lives no longer than its instance,
    /// which may end by failing before the store is dropped (the host exits on an engine failure).
    pub fn clear(&mut self) {
        self.blobs.clear();
        self.held = 0;
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir).unwrap_or_else(|e| {
                panic!(
                    "the zone's spill directory {} cannot be removed: {e}",
                    self.dir.display()
                )
            });
        }
    }
}

impl Drop for SpillStore {
    fn drop(&mut self) {
        self.clear();
    }
}
