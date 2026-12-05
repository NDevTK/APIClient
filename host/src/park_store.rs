//! The profile's park documents: each solving instance's residue (the engine's cold.h park document), kept across
//! sessions so a stopped seed's next run resumes its frontiers instead of starting from the seed. One file per
//! instance, named by the SHA-256 of its key (its first document's name and address, session.rs's residue_key),
//! holding the key, the writer (the digest of the engine module that parked it, which qjs_begin takes beside it),
//! the environment the parking run ran under (a JSON string of `api call value` lines, which the resuming instance
//! adopts before qjs_init) and the document. A session's park that wrote nothing deletes the entry, since its frontier drained.
//!
//! Bounded: the entries together never pass the zone's disk tier budget (spill_store.rs's DiskTier), as the spill
//! blobs never do, so the cold tier holds at most twice that budget on disk. A park that would pass it is not kept
//! and the earlier entry stays, which `[host] @PARKREFUSED` states; the next run then resumes the earlier frontier
//! or starts from its seed, which costs work and loses no finding.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// A residue read back for a document: the module digest that wrote it and its records.
pub struct Residue {
    pub writer: String,
    /// The environment the parking run ran under (`api call value` lines), which the resuming run adopts.
    pub environment: String,
    pub recipes: Vec<u8>,
}

pub struct ParkStore {
    dir: PathBuf,
}

impl ParkStore {
    /// The store in directory `dir`, made if it does not exist.
    pub fn open(dir: &Path) -> ParkStore {
        std::fs::create_dir_all(dir)
            .unwrap_or_else(|e| panic!("the park store {} cannot be made: {e}", dir.display()));
        ParkStore {
            dir: dir.to_owned(),
        }
    }

    fn path(&self, key: &str) -> PathBuf {
        let digest = Sha256::digest(key.as_bytes());
        let name: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        self.dir.join(name)
    }

    /// The residue kept under `key`, if any. The file is this zone's own write, so its first line is
    /// asserted to be `key`.
    pub fn residue(&self, key: &str) -> Option<Residue> {
        let bytes = match std::fs::read(self.path(key)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => panic!("the park store's entry for {key} cannot be read: {e}"),
        };
        let mut lines = bytes.splitn(4, |&b| b == b'\n');
        let (at, writer, environment, recipes) = (
            lines.next().unwrap_or_default(),
            lines.next().unwrap_or_default(),
            lines.next().unwrap_or_default(),
            lines.next().unwrap_or_default(),
        );
        assert!(
            at == key.as_bytes() && !recipes.is_empty(),
            "the park store's entry for {key} names another key or holds no records"
        );
        Some(Residue {
            writer: String::from_utf8(writer.to_vec())
                .unwrap_or_else(|e| panic!("the park store's writer for {key} is not text: {e}")),
            environment: serde_json::from_slice(environment).unwrap_or_else(|e| {
                panic!("the park store's environment for {key} is not a JSON string: {e}")
            }),
            recipes: recipes.to_vec(),
        })
    }

    /// Keeps `recipes`, written by the module `writer`, as the residue under `key`, or deletes its entry
    /// where `recipes` is empty. Answers false, leaving the entry as it was, where the entries would pass `budget`
    /// bytes.
    pub fn put(
        &self,
        key: &str,
        writer: &str,
        environment: &str,
        recipes: &[u8],
        budget: u64,
    ) -> bool {
        let path = self.path(key);
        if recipes.is_empty() {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => panic!("the park store's entry for {key} cannot be removed: {e}"),
            }
            return true;
        }
        assert!(
            !key.contains('\n') && !writer.contains('\n'),
            "a key or writer holds a line break the entry's format separates on"
        );
        let environment = serde_json::to_string(environment).expect("a string is JSON");
        let entry = (key.len() + writer.len() + environment.len() + 3 + recipes.len()) as u64;
        if self.held_besides(&path) + entry > budget {
            return false;
        }
        let tmp = path.with_extension("tmp");
        let mut out = Vec::with_capacity(entry as usize);
        out.extend_from_slice(key.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(writer.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(environment.as_bytes());
        out.push(b'\n');
        out.extend_from_slice(recipes);
        std::fs::write(&tmp, &out)
            .and_then(|()| std::fs::rename(&tmp, &path))
            .unwrap_or_else(|e| panic!("the park store's entry for {key} cannot be written: {e}"));
        true
    }

    /// The bytes every entry but the one at `except` holds.
    fn held_besides(&self, except: &Path) -> u64 {
        std::fs::read_dir(&self.dir)
            .unwrap_or_else(|e| {
                panic!(
                    "the park store {} cannot be listed: {e}",
                    self.dir.display()
                )
            })
            .map(|e| e.unwrap_or_else(|e| panic!("the park store's entry cannot be read: {e}")))
            .filter(|e| e.path() != except)
            .map(|e| {
                e.metadata()
                    .unwrap_or_else(|err| panic!("the park store's entry cannot be sized: {err}"))
                    .len()
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::ParkStore;

    fn fresh_dir(name: &str) -> std::path::PathBuf {
        let mut r = [0u8; 8];
        apiclient_sandbox::platform::fill_random(&mut r);
        let d = std::env::temp_dir().join(format!(
            "apiclient-park-test-{name}-{}",
            u64::from_le_bytes(r)
        ));
        std::fs::create_dir(&d).expect("the test's directory is made");
        d
    }

    /// A residue comes back as written, an empty park deletes the entry, and a park past the budget is not kept.
    #[test]
    fn residues_round_trip_and_are_bounded() {
        let dir = fresh_dir("store");
        let s = ParkStore::open(&dir);
        let (a, b) = ("https://a.test/", "https://b.test/");
        assert!(s.residue(a).is_none());
        assert!(s.put(a, "w1", "wall-clock 0 5\n", b"g0;f-,1", 1000));
        let r = s.residue(a).expect("the residue is kept");
        assert_eq!(
            (r.writer.as_str(), r.environment.as_str(), &r.recipes[..]),
            ("w1", "wall-clock 0 5\n", &b"g0;f-,1"[..])
        );
        assert!(
            s.put(a, "w2", "", b"g1", 1000),
            "a later park replaces the entry"
        );
        assert_eq!(s.residue(a).expect("kept").recipes, b"g1");
        let held = 2 + 1 + "w2".len() as u64 + 1 + 2 + a.len() as u64 + 1;
        assert!(
            !s.put(b, "w", "", &[b'x'; 64], held + 10),
            "past the budget, nothing is kept"
        );
        assert!(s.residue(b).is_none());
        assert!(
            s.put(a, "w2", "", b"", 1000),
            "an empty park deletes the entry"
        );
        assert!(s.residue(a).is_none());
        std::fs::remove_dir(&dir).expect("the store left no entry");
    }
}
