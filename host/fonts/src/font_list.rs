//! The font files of the machine and what is in each. The files are found anew at each visit, by their names and times alone, and
//! what is in one is kept in the profile, so only a file that is new or changed is read again (scanner.rs).
//!
//! The kept list is a file of the profile and still input: one that is damaged or of another form is made anew. It holds, after
//! HEADER, the hash of the rest, and for each file its path, its stamp and its record, each with its length.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, File, Metadata, OpenOptions};
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::face::{self, FORM, FontFace};
use crate::languages::ORTHOGRAPHIES;
use crate::scanner::Scanner;
use crate::settings::Settings;

/// What tells one writing of a file from the next: its size, and its times of change to its bytes and to itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub len: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    fn of(m: &Metadata) -> Stamp {
        Stamp {
            len: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        }
    }

    fn numbers(&self) -> [u64; 5] {
        let (m, c) = (self.modified, self.changed);
        [self.len, m.0 as u64, m.1 as u64, c.0 as u64, c.1 as u64]
    }

    fn of_numbers(n: [u64; 5]) -> Stamp {
        Stamp {
            len: n[0],
            modified: (n[1] as i64, n[2] as i64),
            changed: (n[3] as i64, n[4] as i64),
        }
    }
}

/// Opens the file at `path`, where it is a regular one: another kind could leave the zone waiting for it.
pub fn open(path: &Path) -> io::Result<(File, Stamp)> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)?;
    let m = file.metadata()?;
    if !m.is_file() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    Ok((file, Stamp::of(&m)))
}

/// The files under the settings' directories, in the order fontconfig lists them, on which a tie between two fonts is decided: the
/// directories in the settings' order and those in one another after them, each one's files by the bytes of their names.
pub fn files(settings: &Settings) -> Vec<(PathBuf, Stamp)> {
    let mut dirs: VecDeque<PathBuf> = settings.dirs.iter().cloned().collect();
    // By where a directory really is, since links may lead round.
    let mut seen = HashSet::new();
    let mut all = Vec::new();
    while let Some(dir) = dirs.pop_front() {
        let is_new = fs::canonicalize(&dir).is_ok_and(|real| seen.insert(real));
        let Some(listed) = is_new.then(|| fs::read_dir(&dir).ok()).flatten() else {
            continue;
        };
        let mut names: Vec<_> = listed.flatten().map(|e| e.file_name()).collect();
        names.retain(|n| !n.as_bytes().starts_with(b"."));
        names.sort();
        for name in names {
            let path = dir.join(name);
            let Ok(m) = fs::metadata(&path) else {
                continue;
            };
            if !settings.accepts_file(&path) {
                continue;
            }
            if m.is_dir() {
                dirs.push_back(path);
            } else if m.is_file() {
                all.push((path, Stamp::of(&m)));
            }
        }
    }
    all
}

/// The first bytes of a kept list, by which one of another form is told.
const HEADER: &[u8] = b"apiclient font list\n";

type Kept = HashMap<PathBuf, (Stamp, Vec<u8>)>;

/// What a kept list's form is a function of.
fn form() -> Vec<u8> {
    let languages = Sha256::digest(ORTHOGRAPHIES.as_bytes());
    [HEADER, &FORM.to_le_bytes(), &languages].concat()
}

/// The kept list in `b`, and no more than that where it is one.
fn read_kept(b: &[u8]) -> Option<Kept> {
    fn part<'a>(b: &mut &'a [u8]) -> Option<&'a [u8]> {
        let (len, rest) = b.split_first_chunk()?;
        let (part, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
        *b = rest;
        Some(part)
    }
    let b = b.strip_prefix(form().as_slice())?;
    let (hash, mut b) = b.split_first_chunk::<32>()?;
    if *hash != <[u8; 32]>::from(Sha256::digest(b)) {
        return None;
    }
    let mut kept = Kept::new();
    while !b.is_empty() {
        let path = PathBuf::from(std::ffi::OsString::from_vec(part(&mut b)?.to_vec()));
        let mut numbers = [0; 5];
        for n in &mut numbers {
            let (first, rest) = b.split_first_chunk()?;
            *n = u64::from_le_bytes(*first);
            b = rest;
        }
        let record = part(&mut b)?.to_vec();
        kept.insert(path, (Stamp::of_numbers(numbers), record));
    }
    Some(kept)
}

fn kept_bytes(files: &[FontFile]) -> Vec<u8> {
    let mut b = Vec::new();
    let part = |b: &mut Vec<u8>, bytes: &[u8]| {
        b.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        b.extend_from_slice(bytes);
    };
    for f in files.iter().filter(|f| !f.failed) {
        part(&mut b, f.path.as_os_str().as_bytes());
        for n in f.stamp.numbers() {
            b.extend_from_slice(&n.to_le_bytes());
        }
        part(&mut b, &f.record);
    }
    let hash = Sha256::digest(&b);
    [form().as_slice(), &hash, &b].concat()
}

/// A file under a font directory. One with no fonts is a file that holds none this reads.
pub struct FontFile {
    pub path: PathBuf,
    pub stamp: Stamp,
    pub fonts: Vec<FontFace>,
    record: Vec<u8>,
    /// Whether nothing could be said of it this time: it is read again at the next visit.
    pub failed: bool,
}

impl FontFile {
    /// What a table with this file in it is a function of.
    pub fn state(&self, hash: &mut Sha256) {
        let (seconds, nanos) = self.stamp.modified;
        for part in [self.path.as_os_str().as_bytes(), &self.record] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        for n in [self.stamp.len, seconds as u64, nanos as u64] {
            hash.update(n.to_le_bytes());
        }
    }
}

/// The files, and how many of them were read now.
pub struct FontList {
    pub files: Vec<FontFile>,
    pub read: usize,
    /// Why a file failed, or the list could not be kept.
    pub trouble: Vec<String>,
}

/// The font files of the machine, with what is in each: as `kept` has it, or read by `scanner`. What is in them is then kept
/// there.
pub fn list(settings: &Settings, kept: Option<&Path>, scanner: &mut Scanner) -> FontList {
    let mut known = kept
        .and_then(|at| fs::read(at).ok())
        .and_then(|b| read_kept(&b))
        .unwrap_or_default();
    let before = known.len();
    let mut out = FontList {
        files: Vec::new(),
        read: 0,
        trouble: Vec::new(),
    };
    for (path, stamp) in files(settings) {
        let as_kept = known
            .remove(&path)
            .filter(|(s, _)| *s == stamp)
            .and_then(|(_, record)| Some((face::read(&record)?, record)));
        let read = match as_kept {
            Some(read) => Ok(read),
            None => {
                out.read += 1;
                open(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|(file, _)| scanner.read(file))
            }
        };
        let failed = read.is_err();
        let (fonts, record) = read.unwrap_or_else(|why| {
            out.trouble.push(format!("{}: {why}", path.display()));
            Default::default()
        });
        out.files.push(FontFile {
            path,
            stamp,
            fonts,
            record,
            failed,
        });
    }
    let lost = before != out.files.len() - out.read;
    if let Some(at) = kept.filter(|_| out.read > 0 || lost) {
        // Beside it first, so that a list is whole or the one before it.
        let new = at.with_extension("new");
        let write = fs::write(&new, kept_bytes(&out.files)).and_then(|()| fs::rename(&new, at));
        if let Err(e) = write {
            out.trouble.push(format!("{}: {e}", at.display()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::tests::face;

    #[test]
    fn a_kept_list_is_read_as_it_was_written_or_not_at_all() {
        let fonts = vec![face(&["A"], "Bold", (32, 126))];
        let file = |path: &str, failed| FontFile {
            path: path.into(),
            stamp: Stamp::of_numbers([1, 2, 3, 4, 5]),
            record: face::write(&fonts),
            fonts: fonts.clone(),
            failed,
        };
        let b = kept_bytes(&[file("/a", false), file("/b", true)]);
        let kept = read_kept(&b).expect("a list");
        assert_eq!(kept.len(), 1, "a file that failed is not kept");
        let (stamp, record) = &kept[Path::new("/a")];
        assert_eq!(stamp.numbers(), [1, 2, 3, 4, 5]);
        assert_eq!(face::read(record), Some(fonts));
        for at in 0..b.len() {
            let mut other = b.clone();
            other[at] ^= 1;
            assert!(read_kept(&other).is_none(), "byte {at}");
            assert!(read_kept(&b[..at]).is_none(), "{at} bytes");
        }
    }
}
