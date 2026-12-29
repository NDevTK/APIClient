//! The files of the profile that say something of the person: a row of records, each sealed by a key of its own. A file that is written whole has one.
//!
//! A record is its length, 16 random bytes and what AES-256-GCM (NIST SP 800-38D) makes of its text. Its key is drawn by HKDF-Expand (RFC 5869) from the
//! key of whom the file is of, the name of the file, the random bytes of the first record there, the number of this one and its own random bytes. So one
//! opens in no other file, at no other place, behind no gap and not once the file was written anew, and as no key is there twice there is one nonce.
//!
//! Residual. Not covered: a whole file that is put back as it was earlier, and records that are cut off at the end, which look like a crash. The next
//! diff builds: a count that the system keeps beside the key. Absence shows as: a login of last week is there again, and nothing says so.

pub mod profile_files;

use std::fs::File;
use std::io::{Error, ErrorKind, Read as _};
use std::path::Path;

use apiclient_messages::sealed::{Entry, OPEN, PASSWORD};
use apiclient_messages::{Bytes, Field, Piece, Str};
use apiclient_sandbox::os_crypt::{Key, StoreKey};
use apiclient_sandbox::platform::fill_random;
use apiclient_sandbox::secret::Secret;
use crypto::aes::key_wrap;
use crypto::cipher::{EvpAead, EvpAeadCtx};
use crypto::digest::EvpMd;
use crypto::hkdf::hkdf_expand;
use crypto::mem::openssl_cleanse;

/// The random bytes of a record.
type Own = [u8; 16];
const TAG: usize = 16;
/// Of a record beside its text.
pub const MORE: usize = 4 + size_of::<Own>() + TAG;

/// Where the next record of a file goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    first: Own,
    count: u64,
}

fn drawn() -> Own {
    let mut own = Own::default();
    fill_random(&mut own);
    own
}

fn gcm(key: &Key, name: &str, place: &Place, own: &Own) -> EvpAeadCtx {
    let count = place.count.to_le_bytes();
    let info = [name.as_bytes(), &[0], &place.first, &count, own].concat();
    let mut out = Key::default();
    hkdf_expand(&mut out, EvpMd::Sha256, key, &info).expect("it is short");
    let of = EvpAeadCtx::new(EvpAead::Aes256Gcm, &out).expect("a key of its length");
    openssl_cleanse(&mut out);
    of
}

const NONCE: [u8; 12] = [0; 12];

/// The record of this text for the end of `out`, which is what the file of this name has or is given. `place`: none for the first.
pub fn puts(out: &mut Vec<u8>, key: &Key, name: &str, place: &mut Option<Place>, text: &[u8]) {
    let own = drawn();
    let place = place.get_or_insert(Place {
        first: own,
        count: 0,
    });
    let sealed = gcm(key, name, place, &own).seal_vec(&NONCE, &[], text);
    let length = u32::try_from(sealed.len()).expect("no store has a record so long");
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(&own);
    out.extend_from_slice(&sealed);
    place.count += 1;
}

/// The one record of a file that is written whole.
pub fn whole(key: &Key, name: &str, text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + MORE);
    puts(&mut out, key, name, &mut None, text);
    out
}

/// What `whole` made of a text, or none where these are other bytes.
pub fn opened(key: &Key, name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let mut records = Records::of(name, bytes);
    let text = records.next(key)?;
    records.is_whole().then_some(text)
}

/// The records of a file, one after the other, up to one that does not open.
pub struct Records<'a> {
    name: &'a str,
    rest: &'a [u8],
    place: Option<Place>,
}

impl<'a> Records<'a> {
    pub fn of(name: &'a str, bytes: &'a [u8]) -> Records<'a> {
        Records {
            name,
            rest: bytes,
            place: None,
        }
    }

    pub fn next(&mut self, key: &Key) -> Option<Vec<u8>> {
        let (length, behind) = self.rest.split_first_chunk()?;
        let (own, behind) = behind.split_first_chunk::<16>()?;
        let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
        // No more is allocated than there is.
        let (sealed, behind) = behind.split_at_checked(length)?;
        let place = self.place.clone().unwrap_or(Place {
            first: *own,
            count: 0,
        });
        let text = gcm(key, self.name, &place, own).open_vec(&NONCE, &[], sealed)?;
        self.rest = behind;
        self.place = Some(Place {
            count: place.count + 1,
            ..place
        });
        Some(text)
    }

    /// What is left behind those that were read.
    pub fn rest(&self) -> &'a [u8] {
        self.rest
    }

    /// Whether all of the file was read.
    pub fn is_whole(&self) -> bool {
        self.rest.is_empty()
    }

    /// Where the next record goes behind those that were read.
    pub fn place(self) -> Option<Place> {
        self.place
    }
}

/// The bytes of a file that has no more than so many.
pub fn read(path: &Path, most: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(most as u64 + 1)
        .read_to_end(&mut bytes)?;
    match bytes.len() > most {
        true => Err(Error::new(ErrorKind::FileTooLarge, "it is longer than any")),
        false => Ok(bytes),
    }
}

/// The key of what one storage key has. It stands in an `Entry` that the store's own key seals, so that a site which the person locks has that one
/// entry sealed by the password too, and none of its data written anew.
pub struct SiteKey(Secret);

impl std::ops::Deref for SiteKey {
    type Target = Key;

    fn deref(&self) -> &Key {
        &self.0
    }
}

impl SiteKey {
    pub fn drawn() -> SiteKey {
        let mut key = Key::default();
        fill_random(&mut key);
        SiteKey(Secret::of(&mut key))
    }

    /// The entry of what this storage key has. `by`: the key of the person's password, where the site is behind that.
    pub fn entry(&self, storage_key: &str, by: Option<&Key>) -> Entry {
        let (lock, key) = match by {
            Some(by) => (PASSWORD, key_wrap::wrapped(by, &self.0).to_vec()),
            None => (OPEN, self.0.to_vec()),
        };
        Entry {
            site: Str::new(storage_key),
            lock,
            key: Bytes::new(key).expect("a key is short"),
        }
    }

    /// The key in an entry, or none where it is behind a password of which `by` is not the key, or in a way that this version has not.
    pub fn of(entry: &Entry, by: Option<&Key>) -> Option<SiteKey> {
        let mut key = match entry.lock {
            OPEN => Key::try_from(&entry.key[..]).ok()?,
            PASSWORD => key_wrap::unwrapped(by?, &entry.key)?,
            _ => return None,
        };
        Some(SiteKey(Secret::of(&mut key)))
    }
}

/// What becomes of the lock of a site: the keys of it are those of one store.
pub enum Lock {
    /// The site is behind the person's password from now on, or was, and is open by this key of it.
    Opens(Secret),
    /// It is open no more.
    Closes,
    /// It is behind no password any more. It has to be open.
    Goes,
}

/// The sites that are behind the password and open now, each with the key of that. `is_of`: whether a storage key is one of this site.
pub struct Locks {
    open: Vec<(String, Secret)>,
    is_of: fn(&str, &str) -> bool,
}

impl Locks {
    pub fn new(is_of: fn(&str, &str) -> bool) -> Locks {
        Locks {
            open: Vec::new(),
            is_of,
        }
    }

    pub fn is_of(&self, storage_key: &str, site: &str) -> bool {
        (self.is_of)(storage_key, site)
    }

    /// The site stands as this says from now on.
    pub fn stands(&mut self, site: &str, lock: Lock) {
        self.open.retain(|of| of.0 != site);
        if let Lock::Opens(key) = lock {
            self.open.push((site.to_owned(), key));
        }
    }

    /// By which what is kept for the storage key is sealed. Of one that two such sites have a part in it is the one that was opened first.
    pub fn by(&self, storage_key: &str) -> Option<&Key> {
        let of = self.open.iter().find(|of| self.is_of(storage_key, &of.0));
        of.map(|of| &*of.1)
    }

    /// The key of an entry by whichever of these opens it.
    pub fn opens(&self, entry: &Entry) -> Option<SiteKey> {
        let own = SiteKey::of(entry, None);
        own.or_else(|| {
            let mut all = self.open.iter();
            all.find_map(|of| SiteKey::of(entry, Some(&of.1)))
        })
    }
}

/// A value of the messages as the text of a record.
pub fn text_of(value: &impl Field) -> Vec<u8> {
    let mut text = Vec::new();
    value.write(&mut text);
    text
}

/// The value that a text is, or none.
pub fn value_of<T: Field>(text: &[u8]) -> Option<T> {
    Piece::whole(text).ok()
}

/// The first of the store's keys that opens something, and whether that is one of before, by which nothing is sealed any more.
pub fn by_either<T>(key: &StoreKey, opens: impl Fn(&Key) -> Option<T>) -> Option<(T, bool)> {
    let now = opens(&key.key).map(|of| (of, false));
    now.or_else(|| Some((opens(key.before.as_ref()?)?, true)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: Key = [7; 32];

    fn file(texts: &[&str]) -> Vec<u8> {
        let (mut out, mut place) = (Vec::new(), None);
        for text in texts {
            puts(&mut out, &KEY, "12", &mut place, text.as_bytes());
        }
        out
    }

    fn read_as(key: &Key, name: &str, bytes: &[u8]) -> Vec<String> {
        let mut records = Records::of(name, bytes);
        let next = std::iter::from_fn(|| records.next(key));
        next.map(|text| String::from_utf8(text).expect("ours"))
            .collect()
    }

    #[test]
    fn records_open_where_they_were_put_alone() {
        let bytes = file(&["a", "", "ccc"]);
        assert_eq!(read_as(&KEY, "12", &bytes), ["a", "", "ccc"]);
        assert_eq!(read_as(&KEY, "13", &bytes), [""; 0], "in another file");
        assert_eq!(read_as(&[8; 32], "12", &bytes), [""; 0], "by another key");
        let ends = [0, MORE + 1, 2 * MORE + 1, bytes.len()];
        let of = |at: usize| &bytes[ends[at]..ends[at + 1]];
        assert_eq!(read_as(&KEY, "12", &[of(0), of(2)].concat()), ["a"]);
        assert_eq!(read_as(&KEY, "12", &[of(0), of(2), of(1)].concat()), ["a"]);
        assert_eq!(read_as(&KEY, "12", of(1)), [""; 0], "it is not the first");
        // The same file, written anew: nothing of before stands in it.
        let other = file(&["a", "b", "ccc"]);
        let old = [&other[..ends[1]], of(1)].concat();
        assert_eq!(read_as(&KEY, "12", &old), ["a"]);
        assert!(!bytes.windows(3).any(|of| of == b"ccc"));
    }

    #[test]
    fn a_file_goes_on_behind_what_was_read() {
        let mut bytes = file(&["a", "b"]);
        let mut records = Records::of("12", &bytes);
        while records.next(&KEY).is_some() {}
        assert!(records.is_whole());
        let mut place = records.place();
        puts(&mut bytes, &KEY, "12", &mut place, b"c");
        assert_eq!(read_as(&KEY, "12", &bytes), ["a", "b", "c"]);
    }

    /// Whoever can write into the profile chooses the bytes. Each other byte ends the file before the record that it is in.
    #[test]
    fn every_byte_counts() {
        let bytes = file(&["first", "second", "third"]);
        let lengths = ["first", "second", "third"].map(|text| text.len() + MORE);
        for at in 0..bytes.len() {
            for bit in 0..8 {
                let mut other = bytes.clone();
                other[at] ^= 1 << bit;
                let before = lengths.iter().scan(0, |end, length| {
                    *end += length;
                    Some(*end)
                });
                let before = before.filter(|end| *end <= at).count();
                assert_eq!(read_as(&KEY, "12", &other).len(), before, "{at} {bit}");
            }
        }
        for end in 0..bytes.len() {
            assert!(read_as(&KEY, "12", &bytes[..end]).len() < 3);
        }
        let long = [&u32::MAX.to_le_bytes()[..], &[0; 64]].concat();
        assert_eq!(read_as(&KEY, "12", &long), [""; 0]);
    }

    #[test]
    fn a_key_with_another_lock_is_none() {
        let key = SiteKey::drawn();
        let mut entry = key.entry("https://a.test", None);
        let same = SiteKey::of(&value_of(&text_of(&entry)).expect("an entry"), None);
        assert_eq!(*same.expect("it is open"), *key);
        entry.lock = 1;
        assert!(SiteKey::of(&entry, None).is_none());
    }
}
