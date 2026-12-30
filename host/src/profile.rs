//! The profile: the directory a person's browser state lives in, named `--user-data-dir` as Chromium names it,
//! and the one root of what the host keeps across sessions. Chromium's layout is followed: the user data
//! directory holds a profile directory, `Default`, and each store is a directory of its own inside it. One host at a
//! time stands on a user data directory (process_singleton.rs).
//!
//! The HTTP cache (modules/http_cache) names its move here at its own site.
//!
//! Residual. Not covered: a private window, of whose pages nothing is kept. The next diff builds: a profile that lives in memory alone, for a
//! window of its own. Absence shows as: every page that the person opens stands in the history.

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
    /// machine enters it: its stores hold what the person decided about their pages.
    pub fn open(user_data_dir: &Path) -> Profile {
        let dir = user_data_dir.join("Default");
        std::fs::create_dir_all(&dir)
            .and_then(|()| owner_only(&dir))
            .unwrap_or_else(|e| panic!("the profile {} cannot be made: {e}", dir.display()));
        // What a build that solved in the C engine kept of the person's pages, which nothing reads any more.
        let _ = std::fs::remove_dir_all(dir.join("Park Documents"));
        let _ = std::fs::remove_file(dir.join("Park Documents Lock"));
        // What a build that asked the person for each server let the solver send.
        let _ = std::fs::remove_file(dir.join("Egress Grants"));
        Profile { dir }
    }

    /// Which guesses of the solver's list the person split (apiclient_zone::splits).
    pub fn splits(&self) -> PathBuf {
        self.dir.join("Record Store").join("profile.splits")
    }

    /// The cookies, sealed (apiclient_cookies).
    pub fn cookies(&self) -> PathBuf {
        self.dir.join("Cookies")
    }

    /// The key to what is sealed here, where the system has no place for it, and on Windows as the system sealed it (apiclient_sandbox::os_crypt).
    pub fn key(&self) -> PathBuf {
        self.dir.join("Key")
    }

    /// The width the person gave the solver panel (panel_width.rs).
    pub fn panel_width(&self) -> PathBuf {
        self.dir.join("Panel Width")
    }

    /// The zoom that the person gave each site (zoom_levels.rs).
    pub fn permissions(&self) -> PathBuf {
        self.dir.join("Permissions")
    }

    pub fn zoom_levels(&self) -> PathBuf {
        self.dir.join("Zoom Levels")
    }

    /// The hosts that said that they are asked by `https:` alone (apiclient_zone::strict_transport).
    pub fn strict_hosts(&self) -> PathBuf {
        self.dir.join("Strict Hosts")
    }

    /// The sites that the person isolated, and which of them reach each other (isolation.rs).
    pub fn isolated_sites(&self) -> PathBuf {
        self.dir.join("Isolated Sites")
    }

    /// The sites that are behind the person's password (protected_sites.rs).
    pub fn protected_sites(&self) -> PathBuf {
        self.dir.join("Protected Sites")
    }

    /// It is there while the solver is off, and the sites that it is off for (solver_switch.rs).
    pub fn solver_off(&self) -> PathBuf {
        self.dir.join("Solver Off")
    }

    pub fn unsolved_sites(&self) -> PathBuf {
        self.dir.join("Unsolved Sites")
    }

    /// What the person writes before the address of an origin (marker.rs).
    pub fn markers(&self) -> PathBuf {
        self.dir.join("Markers")
    }

    /// The search engine that the person chose (search_engine.rs).
    pub fn search_engine(&self) -> PathBuf {
        self.dir.join("Search Engine")
    }

    /// The tabs of the window, of this session and of the last one (session_store.rs).
    pub fn session(&self) -> PathBuf {
        self.dir.join("Session")
    }

    /// The pages that the person visited (history_store.rs).
    pub fn history(&self) -> PathBuf {
        self.dir.join("History")
    }

    /// What the sites keep, a directory (site_store.rs).
    pub fn site_storage(&self) -> PathBuf {
        self.dir.join("Site Storage")
    }

    /// The local storage of the sites, a directory (local_storage.rs).
    pub fn local_storage(&self) -> PathBuf {
        self.dir.join("Local Storage")
    }

    /// What is in the machine's font files, as they were last read (apiclient_fonts).
    pub fn font_list(&self) -> PathBuf {
        self.dir.join("Font List")
    }
}
