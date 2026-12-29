//! The sessions of a test, one after the other, over the one file of a store of the profile.

use std::path::PathBuf;

use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::{ProfileFiles, With};

pub struct Sessions {
    dir: PathBuf,
    keys: Result<Keys, NoKey>,
    files: ProfileFiles,
}

/// Keys that were made now.
fn first() -> Keys {
    let mut keys = Keys::of_session();
    keys.is_new = true;
    keys
}

impl Sessions {
    /// Those of the test of this name, over a file that is not there yet.
    pub fn new(name: &str) -> Sessions {
        let dir = format!("apiclient-sessions-{}-{name}", std::process::id());
        let dir = std::env::temp_dir().join(dir);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory of the test's own");
        Sessions {
            dir,
            keys: Ok(first()),
            files: ProfileFiles::start(),
        }
    }

    pub fn file(&self) -> PathBuf {
        self.dir.join("Store")
    }

    pub fn files(&self) -> &ProfileFiles {
        &self.files
    }

    /// What the store of the session before gave is on the disk, and it gives no more.
    pub fn ends(&mut self) {
        self.files.ends();
    }

    /// The store as it begins in the next session.
    pub fn next<T>(&mut self, at: impl FnOnce(PathBuf, With<'_>) -> T) -> T {
        self.ends();
        self.files = ProfileFiles::start();
        let store = at(self.file(), (&self.files, &self.keys));
        if let Ok(keys) = &mut self.keys {
            keys.is_new = false;
        }
        store
    }

    /// The keys of the sessions from now on are these. Those of before.
    pub fn has_keys(&mut self, keys: Result<Keys, NoKey>) -> Result<Keys, NoKey> {
        std::mem::replace(&mut self.keys, keys)
    }
}

impl Drop for Sessions {
    fn drop(&mut self) {
        self.ends();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
