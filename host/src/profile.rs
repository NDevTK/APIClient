//! The profile: the directory a person's browser state lives in, named `--user-data-dir` as Chromium names it,
//! and the one root of what the host keeps across sessions. Chromium's layout is followed: the user data
//! directory holds a profile directory, `Default`, and each store is a directory of its own inside it. One host at a
//! time stands on a user data directory (process_singleton.rs).
//!
//! The content-digest object store (`--store`: the compiled engine module, bodies stored once by digest) is not
//! in the profile. It holds nothing a person's session wrote, only what a digest names, so profiles share it.
//!
//! The HTTP cache (modules/http_cache) names its move here at its own site. Named residual. Not covered: the cookie jar's persistent cookies, which live no longer than the
//! session. Next diff builds the jar as a store in the profile directory. Its absence shows as a second session's
//! request carrying none of the persistent cookies Chrome would send.

use std::io;
use std::path::{Path, PathBuf};

/// The directory `dir` entered by its owner alone, as Chromium makes a profile's (mode 0700).
#[cfg(unix)]
fn owner_only(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// Windows gives a directory its parent's access list, which under a person's own profile folder names that person,
/// the administrators and the system.
#[cfg(not(unix))]
fn owner_only(_: &Path) -> io::Result<()> {
    Ok(())
}

pub struct Profile {
    /// The profile directory inside the user data directory.
    dir: PathBuf,
}

impl Profile {
    /// The profile `Default` of the user data directory `user_data_dir`, made if it does not exist. No other user of the
    /// machine enters it: its stores hold what the person's pages did and the random keys their paths drew from.
    pub fn open(user_data_dir: &Path) -> Profile {
        let dir = user_data_dir.join("Default");
        std::fs::create_dir_all(&dir)
            .and_then(|()| owner_only(&dir))
            .unwrap_or_else(|e| panic!("the profile {} cannot be made: {e}", dir.display()));
        Profile { dir }
    }

    /// The trusted zone's record store (apiclient_zone::record_store).
    pub fn record_store(&self) -> PathBuf {
        self.dir.join("Record Store")
    }

    /// The person's per-origin egress grants (grant_store.rs).
    pub fn egress_grants(&self) -> PathBuf {
        self.dir.join("Egress Grants")
    }

    /// The width the person gave the solver panel (panel_width.rs).
    pub fn panel_width(&self) -> PathBuf {
        self.dir.join("Panel Width")
    }

    /// What is in the machine's font files, as they were last read (apiclient_fonts).
    pub fn font_list(&self) -> PathBuf {
        self.dir.join("Font List")
    }

    /// The lock on the park store (process_singleton.rs's StoreLock), beside it, since every file in it is an entry.
    pub fn park_store_lock(&self) -> PathBuf {
        self.dir.join("Park Documents Lock")
    }

    /// The solving root documents' park documents (park_store.rs).
    pub fn park_store(&self) -> PathBuf {
        self.dir.join("Park Documents")
    }
}
