//! The profile's park documents: each solving instance's residue (the engine's cold.h park document), kept across
//! sessions so a stopped seed's next run resumes its frontiers instead of starting from the seed. One file per
//! instance, named by the SHA-256 of its key (its first document's name and address, session.rs's residue_key),
//! holding the key, the writer (the digest of the engine module that parked it, which qjs_begin takes beside it),
//! the environment the parking run ran under (a JSON string of `api call value` lines, which the resuming instance
//! adopts before qjs_init), the session history entry its first document was seated at (a JSON string, or null for none,
//! which the resuming instance's is seated at) and the document. A session's park that wrote nothing deletes the entry, since its frontier drained.
//!
//! A document names each recorded input it holds (a program's text, a reply's bytes) by a `B<SHA-256 hex>,<length>`
//! record, and the bytes live once in the store, under `blobs/<SHA-256 hex>`, however many entries name them. A blob
//! no entry names is deleted whenever an entry is replaced or deleted.
//!
//! Bounded: the entries and the blobs they name never pass the zone's disk tier budget (spill_store.rs's DiskTier).
//! A stopping instance is told its room (ParkStore::room) and writes its most valuable members that fit; a park still
//! past the budget is not kept and the earlier entry stays, which `[host] @PARKREFUSED` states.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// More than an entry's lines before its document take: its key, its writer, its environment and its history entry.
const ENTRY_HEAD_MAX: u64 = 64 << 10;

/// An entry's lines before its document, and the document.
const ENTRY_PARTS: usize = 5;

/// The residue of a document: the module digest that wrote it, what its run was given, its records and the blobs they name.
pub struct Residue {
    pub writer: String,
    /// The environment the parking run ran under (`api call value` lines), which the resuming run adopts.
    pub environment: String,
    /// The history entry the parking run's first document was seated at (qjs_seat_history_entry's record): an input of
    /// every path it recorded, so a resumed one is seated at it again.
    pub history: Option<String>,
    pub recipes: Vec<u8>,
    /// The bytes of each blob the records name, in record order, which qjs_park_blob_put hands the engine.
    pub blobs: Vec<Vec<u8>>,
}

/// A blob a park document's `B` record names: the SHA-256 of its bytes, as lower-case hex, and their length.
#[derive(Debug, PartialEq, Eq)]
pub struct BlobName {
    pub digest: String,
    pub len: u64,
}

/// The lower-case hex SHA-256 of `bytes`, a blob's name in the store.
pub fn blob_digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The blobs the `B` records of the park document `recipes` (';'-joined records) name, in record order, or why
/// one is not a digest and a length (cold.c's park_blob writes `B<64 lower-case hex digits>,<decimal length>`).
pub fn blob_names(recipes: &[u8]) -> Result<Vec<BlobName>, String> {
    let mut names = Vec::new();
    for rec in recipes.split(|&b| b == b';') {
        let Some(body) = rec.strip_prefix(b"B") else {
            continue;
        };
        let (digest, len) = match body.iter().position(|&b| b == b',') {
            Some(64) => (&body[..64], &body[65..]),
            _ => {
                return Err(format!(
                    "the record B{} is not a digest and a length",
                    String::from_utf8_lossy(body)
                ));
            }
        };
        if !digest
            .iter()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
            || len.is_empty()
            || !len.iter().all(u8::is_ascii_digit)
        {
            return Err(format!(
                "the record B{} is not a digest and a length",
                String::from_utf8_lossy(body)
            ));
        }
        names.push(BlobName {
            digest: String::from_utf8(digest.to_vec()).expect("hex digits are ASCII"),
            len: std::str::from_utf8(len)
                .expect("decimal digits are ASCII")
                .parse()
                .map_err(|e| {
                    format!(
                        "a blob's length {} is out of range: {e}",
                        String::from_utf8_lossy(len)
                    )
                })?,
        });
    }
    Ok(names)
}

pub struct ParkStore {
    dir: PathBuf,
    blobs: PathBuf,
}

impl ParkStore {
    /// The store in directory `dir`, made if it does not exist.
    pub fn open(dir: &Path) -> ParkStore {
        let blobs = dir.join("blobs");
        std::fs::create_dir_all(&blobs)
            .unwrap_or_else(|e| panic!("the park store {} cannot be made: {e}", blobs.display()));
        ParkStore {
            dir: dir.to_owned(),
            blobs,
        }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(blob_digest(key.as_bytes()))
    }

    /// The residue kept under `key`, if any, with the blobs it names. The entry and its blobs are this zone's
    /// own writes, so the entry's first line is asserted to be `key` and each blob to hold the bytes its name
    /// states.
    pub fn residue(&self, key: &str) -> Option<Residue> {
        let bytes = match std::fs::read(self.path(key)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => panic!("the park store's entry for {key} cannot be read: {e}"),
        };
        let mut lines = bytes.splitn(ENTRY_PARTS, |&b| b == b'\n');
        let (at, writer, environment, history, recipes) = (
            lines.next().unwrap_or_default(),
            lines.next().unwrap_or_default(),
            lines.next().unwrap_or_default(),
            lines.next().unwrap_or_default(),
            lines.next().unwrap_or_default(),
        );
        // An entry of a build that kept no history entry has its records on that line: it cannot be resumed.
        let history = serde_json::from_slice(history).ok()?;
        assert!(
            at == key.as_bytes() && !recipes.is_empty(),
            "the park store's entry for {key} names another key or holds no records"
        );
        let names = blob_names(recipes)
            .unwrap_or_else(|e| panic!("the park store's entry for {key} names a blob badly: {e}"));
        let blobs = names
            .iter()
            .map(|n| {
                let b = std::fs::read(self.blobs.join(&n.digest)).unwrap_or_else(|e| {
                    panic!(
                        "the park store's blob {} that {key} names cannot be read: {e}",
                        n.digest
                    )
                });
                assert!(
                    b.len() as u64 == n.len && blob_digest(&b) == n.digest,
                    "the park store's blob {} holds {} bytes that are not the {} its name states",
                    n.digest,
                    b.len(),
                    n.len
                );
                b
            })
            .collect();
        Some(Residue {
            writer: String::from_utf8(writer.to_vec())
                .unwrap_or_else(|e| panic!("the park store's writer for {key} is not text: {e}")),
            environment: serde_json::from_slice(environment).unwrap_or_else(|e| {
                panic!("the park store's environment for {key} is not a JSON string: {e}")
            }),
            history,
            recipes: recipes.to_vec(),
            blobs,
        })
    }

    /// How many bytes a park under `key` may take of the `budget`, its entry and the blobs only it names.
    pub fn room(&self, key: &str, budget: u64) -> u64 {
        let (others, named) = self.entries_besides(&self.path(key));
        let blobs = named.iter().map(|d| {
            std::fs::metadata(self.blobs.join(d))
                .unwrap_or_else(|e| panic!("the park store's blob {d} cannot be sized: {e}"))
                .len()
        });
        budget.saturating_sub(others + blobs.sum::<u64>() + ENTRY_HEAD_MAX)
    }

    /// Keeps `residue` under `key`, whose caller has hashed its blobs against the names its `B` records give them, or
    /// deletes the entry where it has no records. Answers false, leaving the store as it was, where the entries and the
    /// blobs they would name would pass `budget` bytes.
    pub fn put(&self, key: &str, residue: &Residue, budget: u64) -> bool {
        let Residue {
            writer,
            recipes,
            blobs,
            ..
        } = residue;
        let path = self.path(key);
        if recipes.is_empty() {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => panic!("the park store's entry for {key} cannot be removed: {e}"),
            }
            self.collect();
            return true;
        }
        assert!(
            !key.contains('\n') && !writer.contains('\n'),
            "a key or writer holds a line break the entry's format separates on"
        );
        let names = blob_names(recipes)
            .unwrap_or_else(|e| panic!("a park the zone keeps names a blob badly: {e}"));
        assert!(
            names.len() == blobs.len()
                && names
                    .iter()
                    .zip(blobs)
                    .all(|(n, b)| n.len == b.len() as u64),
            "the {} blobs handed with {key}'s park are not the {} its records name",
            blobs.len(),
            names.len()
        );
        let environment = serde_json::to_string(&residue.environment).expect("a string is JSON");
        let history = serde_json::to_string(&residue.history).expect("a string is JSON");
        let head = format!("{key}\n{writer}\n{environment}\n{history}\n");
        let entry = (head.len() + recipes.len()) as u64;
        // The store as it would stand: every other entry, this one, and each blob one of them names, once.
        let (others, mut named) = self.entries_besides(&path);
        let mut held = others + entry;
        for n in &names {
            named.insert(n.digest.clone());
        }
        for d in &named {
            held += match std::fs::metadata(self.blobs.join(d)) {
                Ok(m) => m.len(),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    names
                        .iter()
                        .find(|n| &n.digest == d)
                        .unwrap_or_else(|| {
                            panic!("the park store's entries name the blob {d}, which it lacks")
                        })
                        .len
                }
                Err(e) => panic!("the park store's blob {d} cannot be sized: {e}"),
            };
        }
        if held > budget {
            return false;
        }
        for (n, b) in names.iter().zip(blobs) {
            let at = self.blobs.join(&n.digest);
            if at.exists() {
                continue;
            }
            let tmp = at.with_extension("tmp");
            std::fs::write(&tmp, b)
                .and_then(|()| std::fs::rename(&tmp, &at))
                .unwrap_or_else(|e| {
                    panic!("the park store's blob {} cannot be written: {e}", n.digest)
                });
        }
        let tmp = path.with_extension("tmp");
        let mut out = head.into_bytes();
        out.extend_from_slice(recipes);
        std::fs::write(&tmp, &out)
            .and_then(|()| std::fs::rename(&tmp, &path))
            .unwrap_or_else(|e| panic!("the park store's entry for {key} cannot be written: {e}"));
        self.collect();
        true
    }

    /// The entries' files, the one at `except` aside.
    fn entry_paths(&self, except: Option<&Path>) -> Vec<PathBuf> {
        std::fs::read_dir(&self.dir)
            .unwrap_or_else(|e| {
                panic!(
                    "the park store {} cannot be listed: {e}",
                    self.dir.display()
                )
            })
            .map(|e| {
                e.unwrap_or_else(|e| panic!("the park store's entry cannot be read: {e}"))
                    .path()
            })
            .filter(|p| p.is_file() && Some(p.as_path()) != except)
            .collect()
    }

    /// The bytes every entry but the one at `except` holds, and the blobs those entries name.
    fn entries_besides(&self, except: &Path) -> (u64, HashSet<String>) {
        let mut held = 0;
        let mut named = HashSet::new();
        for p in self.entry_paths(Some(except)) {
            let bytes = std::fs::read(&p).unwrap_or_else(|e| {
                panic!("the park store's entry {} cannot be read: {e}", p.display())
            });
            held += bytes.len() as u64;
            let mut parts = bytes.splitn(ENTRY_PARTS, |&b| b == b'\n');
            let recipes = parts.nth(ENTRY_PARTS - 1).unwrap_or_default();
            let names = blob_names(recipes).unwrap_or_else(|e| {
                panic!(
                    "the park store's entry {} names a blob badly: {e}",
                    p.display()
                )
            });
            named.extend(names.into_iter().map(|n| n.digest));
        }
        (held, named)
    }

    /// Deletes every blob no entry names.
    fn collect(&self) {
        let (_, named) = self.entries_besides(Path::new(""));
        for e in std::fs::read_dir(&self.blobs)
            .unwrap_or_else(|e| panic!("the park store's blobs cannot be listed: {e}"))
        {
            let p = e
                .unwrap_or_else(|e| panic!("the park store's blob cannot be read: {e}"))
                .path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if !named.contains(name) {
                std::fs::remove_file(&p).unwrap_or_else(|e| {
                    panic!(
                        "the park store's blob {} cannot be removed: {e}",
                        p.display()
                    )
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{BlobName, ENTRY_HEAD_MAX, ParkStore, Residue, blob_digest, blob_names};

    /// A residue of `writer`'s, whose run was seated at no history entry.
    fn residue(writer: &str, recipes: &[u8], blobs: &[Vec<u8>]) -> Residue {
        Residue {
            writer: writer.to_owned(),
            environment: String::new(),
            history: None,
            recipes: recipes.to_vec(),
            blobs: blobs.to_vec(),
        }
    }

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
        let mut first = residue("w1", b"g0;f-,1", &[]);
        first.environment = "wall-clock 0 5\n".to_owned();
        first.history = Some("1 0 auto 0 0 -".to_owned());
        assert!(s.put(a, &first, 1000));
        let r = s.residue(a).expect("the residue is kept");
        assert_eq!(
            (r.writer.as_str(), r.environment.as_str(), &r.recipes[..]),
            ("w1", "wall-clock 0 5\n", &b"g0;f-,1"[..])
        );
        assert_eq!(r.history, first.history);
        std::fs::write(s.path(a), format!("{a}\nw1\n\"\"\ng0;f-,1")).expect("written");
        assert!(
            s.residue(a).is_none(),
            "an entry with no history line is not resumed"
        );
        assert!(
            s.put(a, &residue("w2", b"g1", &[]), 1000),
            "a later park replaces the entry"
        );
        assert_eq!(s.residue(a).expect("kept").recipes, b"g1");
        let held = (a.len() + "\nw2\n\"\"\nnull\ng1".len()) as u64;
        assert_eq!(
            (
                s.room(a, held + ENTRY_HEAD_MAX),
                s.room(b, held + 9 + ENTRY_HEAD_MAX),
                s.room(b, held)
            ),
            (held, 9, 0),
            "an entry's own bytes are its room again, another's are not"
        );
        assert!(
            !s.put(b, &residue("w", &[b'x'; 64], &[]), held + 10),
            "past the budget, nothing is kept"
        );
        assert!(s.residue(b).is_none());
        assert!(
            s.put(a, &residue("w2", b"", &[]), 1000),
            "an empty park deletes the entry"
        );
        assert!(s.residue(a).is_none());
        std::fs::remove_dir(dir.join("blobs")).expect("the store left no blob");
        std::fs::remove_dir(&dir).expect("the store left no entry");
    }

    /// A blob two entries name is stored once, counted once against the budget, handed back with each residue,
    /// and deleted once no entry names it.
    #[test]
    fn blobs_are_stored_once_and_collected() {
        let dir = fresh_dir("blobs");
        let s = ParkStore::open(&dir);
        let (a, b) = ("https://a.test/", "https://b.test/");
        let (x, y) = (vec![7u8; 100], vec![0u8, 1, 2]);
        let doc = |blobs: &[&Vec<u8>]| {
            let mut d = b"g0".to_vec();
            for bl in blobs {
                d.extend_from_slice(
                    format!(";B{},{};y1,0,1", blob_digest(bl), bl.len()).as_bytes(),
                );
            }
            d
        };
        let (da, db) = (doc(&[&x]), doc(&[&x, &y]));
        assert_eq!(
            blob_names(&db).expect("named"),
            [&x, &y].map(|bl| BlobName {
                digest: blob_digest(bl),
                len: bl.len() as u64
            })
        );
        assert!(s.put(a, &residue("w", &da, std::slice::from_ref(&x)), 1000));
        let entry_a = std::fs::metadata(dir.join(blob_digest(a.as_bytes())))
            .expect("kept")
            .len();
        let entry_b = (b.len() + "\nw\n\"\"\nnull\n".len() + db.len()) as u64;
        let of_b = residue("w", &db, &[x.clone(), y.clone()]);
        assert!(
            !s.put(b, &of_b, entry_a + entry_b + 100 + 2),
            "the budget counts every blob the entries name, each once"
        );
        assert!(s.put(b, &of_b, entry_a + entry_b + 100 + 3));
        assert_eq!(
            std::fs::read_dir(dir.join("blobs"))
                .expect("listed")
                .count(),
            2,
            "x is stored once"
        );
        assert_eq!(s.residue(b).expect("kept").blobs, [x.clone(), y.clone()]);
        assert!(s.put(b, &residue("w", b"", &[]), 1000), "b's entry goes");
        assert_eq!(s.residue(a).expect("kept").blobs, std::slice::from_ref(&x));
        assert!(
            !dir.join("blobs").join(blob_digest(&y)).exists(),
            "y, named by no entry, is collected"
        );
        assert!(s.put(a, &residue("w", b"", &[]), 1000));
        assert_eq!(
            std::fs::read_dir(dir.join("blobs"))
                .expect("listed")
                .count(),
            0
        );
        assert!(
            blob_names(b"g0;Bzz,1").is_err(),
            "a record that is no digest is refused"
        );
        std::fs::remove_dir(dir.join("blobs")).expect("empty");
        std::fs::remove_dir(&dir).expect("empty");
    }
}
