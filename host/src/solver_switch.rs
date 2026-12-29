//! Whether the pages of the person's are solved: a switch for the browser, and one for each site of a tab, which holds for the frames and the workers of
//! its page too. The browser's goes before a site's. It is the zone's own: no page and no renderer can ask how one stands, or change it.
//!
//! The browser's is a file of its own that is there while the solver is off, so that it holds where the system has no key. The sites are the person's
//! and are sealed (apiclient_seal::profile_files). Where their file does not open nobody knows which they were, and so nothing is solved before the
//! person turns the solver on.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::{Standing, StoreFile, With};

use crate::site::Site;

const MAGIC: &str = "apiclient-unsolved-sites/1";

/// What keeps a page from being solved.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Off {
    Browser,
    Site,
}

pub struct SolverSwitch {
    /// Of the browser's. None: this run alone knows it.
    path: Option<PathBuf>,
    is_off: bool,
    file: StoreFile,
    /// By `Site::host`: of either scheme.
    sites: BTreeSet<String>,
}

fn read(text: &str) -> Option<BTreeSet<String>> {
    let mut lines = text.lines();
    lines.next().filter(|first| *first == MAGIC)?;
    Some(lines.map(str::to_owned).collect())
}

impl SolverSwitch {
    /// As the profile has it at these two paths, neither of which need exist yet.
    pub fn at([path, sites]: [&Path; 2], with: With<'_>) -> SolverSwitch {
        let (file, sites) = StoreFile::open(sites.to_owned(), with, read);
        SolverSwitch {
            is_off: path.exists() || file.standing() == Standing::Unopened,
            path: Some(path.to_owned()),
            file,
            sites: sites.unwrap_or_default(),
        }
    }

    /// One that is on, and that nothing keeps.
    #[cfg(test)]
    pub fn none() -> SolverSwitch {
        SolverSwitch {
            path: None,
            is_off: false,
            file: StoreFile::nowhere(),
            sites: BTreeSet::new(),
        }
    }

    /// It is off for this run, whatever the profile has: `--disable-solver`.
    pub fn is_off_for_now(&mut self) {
        self.is_off = true;
    }

    /// What keeps the pages of a tab with this site from being solved.
    pub fn off(&self, site: &Site) -> Option<Off> {
        let is_its = site.host().is_some_and(|host| self.has(host));
        match self.is_off {
            true => Some(Off::Browser),
            false => is_its.then_some(Off::Site),
        }
    }

    /// Whether the browser's is on.
    pub fn is_on(&self) -> bool {
        !self.is_off
    }

    /// Whether the site of this host is off, however the browser's stands.
    pub fn has(&self, host: &str) -> bool {
        self.sites.contains(host)
    }

    pub fn sites(&self) -> impl Iterator<Item = &str> {
        self.sites.iter().map(|of| &of[..])
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }

    /// The person turns the browser's.
    pub fn turns(&mut self, is_on: bool) {
        self.is_off = !is_on;
        let Some(path) = &self.path else {
            return;
        };
        let done = match is_on {
            false => std::fs::write(path, ""),
            true => std::fs::remove_file(path).or_else(|why| match why.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(why),
            }),
        };
        if let Err(why) = done {
            eprintln!("[host] {} is not kept: {why}", path.display());
        }
    }

    /// The person turns a site's.
    pub fn turns_site(&mut self, host: &str, is_on: bool) {
        match is_on {
            true => _ = self.sites.remove(host),
            false => _ = self.sites.insert(host.to_owned()),
        }
        self.keep();
    }

    /// No site is off any more by itself, and what did not open keeps the browser's off no longer.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        if self.standing() == Standing::Unopened {
            self.is_off = self.path.as_ref().is_some_and(|path| path.exists());
        }
        self.sites.clear();
        self.file.clears(keys);
    }

    fn keep(&mut self) {
        let lines = std::iter::once(MAGIC).chain(self.sites.iter().map(String::as_str));
        let text = lines.map(|line| format!("{line}\n")).collect();
        self.file.is(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sessions::Sessions;

    fn site(address: &str) -> Site {
        Site::of_url(&url::Url::parse(address, None).expect("an address"))
    }

    #[test]
    fn the_browsers_goes_before_a_sites() {
        let mut of = SolverSwitch::none();
        let [bank, other] = ["https://www.bank.test/", "https://other.test/"].map(site);
        assert_eq!(of.off(&bank), None);
        of.turns_site("bank.test", false);
        assert_eq!((of.off(&bank), of.off(&other)), (Some(Off::Site), None));
        assert_eq!(of.off(&site("http://bank.test/")), Some(Off::Site));
        of.turns(false);
        let both = [&bank, &other, &Site::NOBODY].map(|site| of.off(site));
        assert_eq!(both, [Some(Off::Browser); 3]);
        of.turns(true);
        assert_eq!((of.off(&bank), of.off(&other)), (Some(Off::Site), None));
        of.turns_site("bank.test", true);
        assert_eq!(of.off(&bank), None);
    }

    #[test]
    fn both_stand_as_they_did_in_the_next_session() {
        let mut sessions = Sessions::new("solver-switch");
        let path = sessions.file().with_extension("off");
        let opens = |sites: PathBuf, with: With<'_>| SolverSwitch::at([&path, &sites], with);
        let mut of = sessions.next(opens);
        assert!(of.is_on());
        of.turns(false);
        of.turns_site("bank.test", false);
        let mut of = sessions.next(opens);
        assert!(!of.is_on() && of.has("bank.test"));
        of.turns(true);
        let mut of = sessions.next(opens);
        assert!(of.is_on() && of.has("bank.test"));
        of.is_off_for_now();
        assert!(!of.is_on() && sessions.next(opens).is_on());
        sessions.ends();
        // Nobody knows which sites were off, so nothing is solved.
        std::fs::write(sessions.file(), "nothing that opens").expect("a file");
        assert!(!sessions.next(opens).is_on());
    }
}
