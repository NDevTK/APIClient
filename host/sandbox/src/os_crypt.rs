//! The keys that the person's own system keeps for this browser, as Chromium's components/os_crypt has them: what the profile holds of the person's
//! logins is sealed with one, so that who has its files alone has nothing. Windows seals the key by the person's login (CryptProtectData), macOS
//! keeps it in their Keychain, and Linux in the service of org.freedesktop.secrets, where one runs. It is asked once in a session.
//!
//! Residual. Not covered: the memory that the key came through here, the answers of the Keychain and of the bus, which is freed and not overwritten. The
//! next diff builds: those answers read into bytes that are overwritten. Absence shows as: the key in an image of this process's memory.

use std::path::Path;

use crypto::digest::EvpMd;
use crypto::hkdf::hkdf;
use crypto::mem::openssl_cleanse;

use crate::backend;
use crate::secret::Secret;

/// The name that the person sees it by in what their system shows.
#[cfg(unix)]
pub(crate) const LABEL: &str = "APIClient Safe Storage";

pub type Key = [u8; 32];

/// Who has the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeper {
    /// The system, which gives it to the person alone.
    System,
    /// A file of the profile that the person alone can read: the system has no place for one.
    File,
}

/// What the system or the file has for all stores of the profile, and beside it the key of the file, where what was sealed before may be by that. No
/// store sees it: each has a key of its own that is drawn from it, and it is overwritten as it goes.
pub struct Keys {
    pub(crate) key: Key,
    pub keeper: Keeper,
    pub(crate) before: Option<Key>,
    /// It was made now: nothing was ever sealed for this profile.
    pub is_new: bool,
}

impl Drop for Keys {
    fn drop(&mut self) {
        openssl_cleanse(&mut self.key);
        if let Some(before) = &mut self.before {
            openssl_cleanse(before);
        }
    }
}

/// The key of one store for the session: what seals, and what opens beside it what was sealed before.
pub struct StoreKey {
    pub key: Secret,
    pub keeper: Keeper,
    pub before: Option<Secret>,
}

impl Keys {
    /// Those of a session that nobody keeps.
    pub fn of_session() -> Keys {
        Keys {
            key: drawn(),
            keeper: Keeper::File,
            before: None,
            is_new: false,
        }
    }

    /// That of the store of this name, which no other name gives: HKDF (RFC 5869) with the name as its info.
    pub fn of(&self, store: &str) -> StoreKey {
        let info = format!("APIClient {store}/1");
        let of = |from: &Key| {
            let mut key = Key::default();
            hkdf(&mut key, EvpMd::Sha256, from, &[], info.as_bytes()).expect("it is short");
            Secret::of(&mut key)
        };
        StoreKey {
            key: of(&self.key),
            keeper: self.keeper,
            before: self.before.as_ref().map(of),
        }
    }
}

/// The same of what the system answered.
pub fn key_of(keys: &Result<Keys, NoKey>, store: &str) -> Result<StoreKey, NoKey> {
    let of = keys.as_ref().map(|keys| keys.of(store));
    of.map_err(NoKey::clone)
}

impl StoreKey {
    /// One that nobody keeps, for what is gone with the session.
    pub fn of_session() -> StoreKey {
        Keys::of_session().of("nothing")
    }
}

/// No key stands in a log.
impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a key by {:?}", self.keeper)
    }
}

/// Why there is no key.
#[derive(Clone, Debug)]
pub struct NoKey {
    pub why: String,
    /// The one that is there will never be one again, and `keys_anew` makes another.
    pub is_lost: bool,
}

impl NoKey {
    pub(crate) fn now(why: String) -> NoKey {
        let is_lost = false;
        NoKey { why, is_lost }
    }

    pub(crate) fn ever(why: String) -> NoKey {
        let is_lost = true;
        NoKey { why, is_lost }
    }
}

/// The keys of the profile that has its file at `file`, which are made where there are none. `asks`: the system may ask the person for them. An
/// error says why the system does not give the one it has, and then nothing takes its place.
pub fn keys(file: &Path, asks: bool) -> Result<Keys, NoKey> {
    backend::os_crypt::keys(file, asks)
}

/// The same once nothing is sealed any more: one that is lost makes room for another. Nobody is asked.
pub fn keys_anew(file: &Path) -> Result<Keys, NoKey> {
    let no = match keys(file, false) {
        Err(no) if no.is_lost => no,
        keys => return keys,
    };
    match std::fs::remove_file(file) {
        Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
            let why = format!("{}, and its file stays: {why}", no.why);
            Err(NoKey::now(why))
        }
        _ => backend::os_crypt::renewed(file),
    }
}

/// The number that a new key is.
pub(crate) fn drawn() -> Key {
    let mut key = Key::default();
    crate::platform::fill_random(&mut key);
    key
}

/// `system`: the key that the system has, where it keeps any, and whether it was made now.
#[cfg(unix)]
pub(crate) fn beside_file(system: Option<(Key, bool)>, file: &Path) -> Result<Keys, NoKey> {
    let wrong = |why| format!("the key of the profile, {}, {why}", file.display());
    let kept = match std::fs::read(file) {
        Ok(kept) => match Key::try_from(kept) {
            Ok(key) => Some(key),
            // Nothing asks for it any more but what it sealed, which is lost.
            Err(_) if system.is_some() => None,
            Err(_) => return Err(NoKey::ever(wrong("is no key".to_owned()))),
        },
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => None,
        Err(why) => return Err(NoKey::now(wrong(format!("cannot be read: {why}")))),
    };
    if let Some((key, is_new)) = system {
        return Ok(Keys {
            key,
            keeper: Keeper::System,
            is_new: is_new && kept.is_none(),
            before: kept,
        });
    }
    let is_new = kept.is_none();
    let key = match kept {
        Some(key) => key,
        None => {
            let key = drawn();
            crate::platform::replaces(file, &key)
                .map_err(|why| NoKey::now(wrong(format!("cannot be made: {why}"))))?;
            key
        }
    };
    Ok(Keys {
        key,
        keeper: Keeper::File,
        before: None,
        is_new,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn the_key_of_a_file_is_the_owners_alone_and_goes_along_with_one_of_the_system() {
        let dir = std::env::temp_dir().join(format!("os-crypt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let file = dir.join("Key");
        let first = beside_file(None, &file).expect("a key");
        assert_eq!((first.keeper, first.before), (Keeper::File, None));
        assert!(first.is_new && !beside_file(None, &file).expect("a key").is_new);
        let mode = std::fs::metadata(&file).expect("it is there").permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);
        assert_eq!(beside_file(None, &file).expect("a key").key, first.key);
        let of_system = beside_file(Some(([7; 32], true)), &file).expect("a key");
        assert_eq!((of_system.keeper, of_system.key), (Keeper::System, [7; 32]));
        assert_eq!(of_system.before, Some(first.key));
        assert!(
            !of_system.is_new,
            "something was sealed by that of the file"
        );
        std::fs::write(&file, b"short").expect("it is ours");
        assert!(beside_file(None, &file).is_err_and(|no| no.is_lost));
        assert_eq!(
            beside_file(Some(([7; 32], true)), &file)
                .expect("a key")
                .key,
            [7; 32]
        );
        assert_eq!(format!("{of_system:?}"), "a key by System");
        let (a, b) = (of_system.of("a"), of_system.of("b"));
        assert!(*a.key != *b.key && *a.key != of_system.key);
        let before = a.before.expect("the file has one");
        assert_eq!(*before, *first.of("a").key);
        std::fs::remove_dir_all(&dir).expect("it is ours");
    }
}
