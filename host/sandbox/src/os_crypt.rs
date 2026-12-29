//! The keys that the person's own system keeps for this browser, as Chromium's components/os_crypt has them: what the profile holds of the person's
//! logins is sealed with one, so that who has its files alone has nothing. Windows seals the key by the person's login (CryptProtectData), macOS
//! keeps it in their Keychain, and Linux in the service of org.freedesktop.secrets, where one runs.
//!
//! Residual. Not covered: the memory that the key came through here, the answers of the Keychain and of the bus, which is freed and not overwritten. The
//! next diff builds: those answers read into bytes that are overwritten. Absence shows as: the key in an image of this process's memory.

use std::path::Path;

use crate::backend;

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

/// What seals from now on, and beside it the key of the file, where what was sealed before may be by that.
#[derive(Debug)]
pub struct Keys {
    pub key: Key,
    pub keeper: Keeper,
    pub before: Option<Key>,
}

/// The keys of the profile that has its file at `file`, which are made where there are none. `asks`: the system may ask the person for them. An
/// error says why the system does not give the one it has, and then nothing takes its place.
pub fn keys(file: &Path, asks: bool) -> Result<Keys, String> {
    backend::os_crypt::keys(file, asks)
}

/// The number that a new key is.
pub(crate) fn drawn() -> Key {
    let mut key = Key::default();
    crate::platform::fill_random(&mut key);
    key
}

/// `system`: the key that the system has, where it keeps any.
#[cfg(unix)]
pub(crate) fn beside_file(system: Option<Key>, file: &Path) -> Result<Keys, String> {
    let wrong = |why| format!("the key of the profile, {}, {why}", file.display());
    let kept = match std::fs::read(file) {
        Ok(kept) => Some(Key::try_from(kept).map_err(|_| wrong("is no key".to_owned()))?),
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => None,
        Err(why) => return Err(wrong(format!("cannot be read: {why}"))),
    };
    if let Some(key) = system {
        return Ok(Keys {
            key,
            keeper: Keeper::System,
            before: kept,
        });
    }
    let key = match kept {
        Some(key) => key,
        None => {
            let key = drawn();
            made(file, &key).map_err(|why| wrong(format!("cannot be made: {why}")))?;
            key
        }
    };
    Ok(Keys {
        key,
        keeper: Keeper::File,
        before: None,
    })
}

/// A file that its owner alone reads from its first byte on. One that was left half written has no name.
#[cfg(unix)]
fn made(file: &Path, key: &Key) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    let new = file.with_extension("new");
    let _ = std::fs::remove_file(&new);
    let mut options = std::fs::OpenOptions::new();
    let mut to = options
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?;
    to.write_all(key)?;
    to.sync_all()?;
    std::fs::rename(&new, file)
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
        let mode = std::fs::metadata(&file).expect("it is there").permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);
        assert_eq!(beside_file(None, &file).expect("a key").key, first.key);
        let of_system = beside_file(Some([7; 32]), &file).expect("a key");
        assert_eq!((of_system.keeper, of_system.key), (Keeper::System, [7; 32]));
        assert_eq!(of_system.before, Some(first.key));
        std::fs::write(&file, b"short").expect("it is ours");
        assert!(beside_file(None, &file).is_err());
        std::fs::remove_dir_all(&dir).expect("it is ours");
    }
}
