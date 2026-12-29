//! The sites that the person put behind their password. What such a one keeps (cookies, storage, caches) is sealed by a key that the password alone
//! makes, beside the system's seal, and nothing goes there or to its server until the person opened it in the browser's own box. It is open until its
//! last tab closes, the person locks it or the browser ends. There is one password, and each site and store has a key of its own of it
//! (`apiclient_cookies::password`): what opens one site opens no other.
//!
//! This file has the names, what the password is known by, and how dear a guess is. A wrong password costs the same time as the right one and says
//! nothing else, and no count of tries keeps the person out.
//!
//! Residual. Not covered: the machine that sleeps or whose screen is locked, and another program of the person's that reads this one's memory while a site
//! is open. The next diff builds: both as reasons to lock, on Windows first, and there a key that the system gives to this program alone. Absence shows
//! as: a site that is open still when the person comes back to the machine.
//!
//! Residual. Not covered: another password in the place of the one that is there. The next diff builds: a box that asks for both and wraps the keys of
//! all stores anew. Absence shows as: a person who takes each site out of the password's reach to have another one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use apiclient_cookies::password::COST;
use apiclient_messages::Bytes;
use apiclient_messages::cookies::SiteName;
use apiclient_messages::password::{Asks, Cost};
use apiclient_sandbox::platform::fill_random;
use apiclient_seal::profile_files::{ProfileFiles, Standing, StoreFile, With};

const MAGIC: &str = "apiclient-protected-sites/1";

/// How the password is known, and what a guess costs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Known {
    cost: Cost,
    salt: [u32; 8],
    check: [u32; 8],
}

pub struct ProtectedSites {
    file: StoreFile,
    /// None where no site is behind one.
    known: Option<Known>,
    /// By the registrable domain or the address, each with whether it was isolated before.
    all: BTreeMap<String, bool>,
    open: BTreeSet<String>,
    /// Those of them that the person left, and that are open yet for what their pages sent as they went.
    left: BTreeSet<String>,
}

fn words(text: &str) -> Option<[u32; 8]> {
    let mut all = [0; 8];
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    for (at, word) in all.iter_mut().enumerate() {
        *word = u32::from_str_radix(&text[8 * at..][..8], 16).ok()?;
    }
    Some(all)
}

fn hex(words: &[u32; 8]) -> String {
    words.iter().map(|word| format!("{word:08x}")).collect()
}

fn read(text: &str) -> Option<(Option<Known>, BTreeMap<String, bool>)> {
    let mut lines = text.lines();
    lines.next().filter(|first| *first == MAGIC)?;
    let Some(first) = lines.next() else {
        return Some((None, BTreeMap::new()));
    };
    let [n, r, p, salt, check] = first.split('\t').collect::<Vec<_>>()[..] else {
        return None;
    };
    let known = Known {
        cost: Cost {
            n: n.parse().ok()?,
            r: r.parse().ok()?,
            p: p.parse().ok()?,
        },
        salt: words(salt)?,
        check: words(check)?,
    };
    let site = |line: &str| {
        let (was_isolated, site) = line.split_once('\t')?;
        let was_isolated = ["no", "yes"].iter().position(|of| *of == was_isolated)?;
        Some((site.to_owned(), was_isolated == 1))
    };
    Some((Some(known), lines.map(site).collect::<Option<_>>()?))
}

impl ProtectedSites {
    /// Those kept at `path`, which need not exist yet. None of them is open.
    pub fn at(path: PathBuf, with: With<'_>) -> ProtectedSites {
        let (file, read) = StoreFile::open(path, with, read);
        let (known, all) = read.unwrap_or_default();
        ProtectedSites {
            file,
            known,
            all,
            open: BTreeSet::new(),
            left: BTreeSet::new(),
        }
    }

    pub fn none() -> ProtectedSites {
        ProtectedSites {
            file: StoreFile::nowhere(),
            known: None,
            all: BTreeMap::new(),
            open: BTreeSet::new(),
            left: BTreeSet::new(),
        }
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }

    pub fn has(&self, site: &str) -> bool {
        self.all.contains_key(site)
    }

    pub fn all(&self) -> impl Iterator<Item = &str> {
        self.all.keys().map(|of| &of[..])
    }

    /// Whether nothing may go there now.
    pub fn is_locked(&self, site: &str) -> bool {
        self.is_shut(site) || self.left.contains(site)
    }

    /// Whether what it keeps is shut too, and its keys are nowhere.
    pub fn is_shut(&self, site: &str) -> bool {
        self.has(site) && !self.open.contains(site)
    }

    /// The person left it: whoever goes there from now on is asked for the password, though it is not shut yet.
    pub fn is_left(&mut self, site: &str) {
        debug_assert!(
            self.open.contains(site),
            "nobody was in a site that is shut"
        );
        self.left.insert(site.to_owned());
    }

    pub fn open(&self) -> impl Iterator<Item = &str> {
        self.open.iter().map(|of| &of[..])
    }

    /// Whether the person has a password for sites already.
    pub fn has_password(&self) -> bool {
        self.known.is_some()
    }

    /// What the process that makes the keys is asked for this site, by the password that the person wrote. None where one of the two is too long.
    pub fn asks(&self, password: &[u8], site: &str) -> Option<Asks> {
        let new = || {
            let salt = std::array::from_fn(|_| {
                let mut four = [0; 4];
                fill_random(&mut four);
                u32::from_le_bytes(four)
            });
            (COST, salt)
        };
        let (cost, salt) = self.known.map_or_else(new, |of| (of.cost, of.salt));
        Some(Asks {
            password: Bytes::new(password)?,
            cost,
            salt,
            check: self.known.map(|of| of.check),
            site: SiteName::new(site)?,
        })
    }

    /// Puts a site behind the password. This list says so first, and the stores seal by it then: were it the other way around, and the browser killed
    /// between, nobody would know that the site opens by one. Where either cannot be done the site is behind none, and what it keeps stands as before.
    pub fn puts(
        &mut self,
        (asked, check): (&Asks, [u32; 8]),
        was_isolated: bool,
        files: &ProfileFiles,
        stores: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        self.protects(asked, check, was_isolated);
        files.is_through();
        let done = match self.standing() {
            Standing::Kept => stores(),
            _ => Err("This cannot be kept on the disk now, so nothing was changed.".to_owned()),
        };
        if done.is_err() {
            self.frees(&asked.site);
        }
        done
    }

    /// The site is behind the password that was `asked` for and is known by `check`, and open. `was_isolated`: before that.
    pub(crate) fn protects(&mut self, asked: &Asks, check: [u32; 8], was_isolated: bool) {
        self.known.get_or_insert(Known {
            cost: asked.cost,
            salt: asked.salt,
            check,
        });
        let site = asked.site.to_string();
        self.all.insert(site.clone(), was_isolated);
        self.open.insert(site);
        self.keep();
    }

    pub fn opens(&mut self, site: &str) {
        debug_assert!(self.has(site), "a site opens that nobody locked");
        self.open.insert(site.to_owned());
    }

    pub fn closes(&mut self, site: &str) {
        self.open.remove(site);
        self.left.remove(site);
    }

    /// The site is behind no password any more. Whether it was isolated before it was, or none where it was behind none. With the last one the password
    /// goes.
    pub fn frees(&mut self, site: &str) -> Option<bool> {
        self.closes(site);
        let was_isolated = self.all.remove(site)?;
        if self.all.is_empty() {
            self.known = None;
        }
        self.keep();
        Some(was_isolated)
    }

    fn keep(&self) {
        let known = self.known.iter().map(|of| {
            let Cost { n, r, p } = of.cost;
            format!("{n}\t{r}\t{p}\t{}\t{}\n", hex(&of.salt), hex(&of.check))
        });
        let sites = self.all.iter().map(|(site, was_isolated)| {
            let was_isolated = if *was_isolated { "yes" } else { "no" };
            format!("{was_isolated}\t{site}\n")
        });
        let lines: String = known.chain(sites).collect();
        self.file.is(format!("{MAGIC}\n{lines}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sessions::Sessions;
    use apiclient_cookies::CookieStore;
    use apiclient_sandbox::os_crypt::StoreKey;
    use apiclient_sandbox::secret::Secret;
    use std::ffi::OsString;

    #[test]
    fn a_site_stays_protected_and_is_locked_at_each_start() {
        let mut sessions = Sessions::new("protected-sites");
        let (bank, shop) = ("bank.test", "shop.test");
        let mut all = sessions.next(ProtectedSites::at);
        assert!(!all.has(bank) && !all.has_password());
        let asked = all.asks(b"one", bank).expect("it is short");
        assert_eq!((asked.cost, asked.check), (COST, None));
        all.protects(&asked, [7; 8], false);
        let other = all.asks(b"one", shop).expect("it is short");
        all.protects(&other, [7; 8], true);
        assert!(all.has(bank) && !all.is_locked(bank));
        assert!(!all.is_locked("other.test"));
        let mut all = sessions.next(ProtectedSites::at);
        assert!(all.is_locked(bank) && all.is_locked(shop));
        let again = all.asks(b"two", bank).expect("it is short");
        assert_eq!((again.cost, again.salt), (asked.cost, asked.salt));
        assert_eq!(again.check, Some([7; 8]));
        all.opens(bank);
        assert!(!all.is_locked(bank));
        all.is_left(bank);
        assert!(all.is_locked(bank) && !all.is_shut(bank));
        all.closes(bank);
        assert!(all.is_locked(bank) && all.is_shut(bank));
        all.opens(bank);
        assert!(!all.is_locked(bank));
        all.closes(bank);
        assert_eq!(all.frees(shop), Some(true));
        assert!(all.has_password());
        assert_eq!(all.frees(bank), Some(false));
        assert!(!sessions.next(ProtectedSites::at).has_password());
    }

    /// The cookies stand in the open where their process does not take the key, and the list is not to say otherwise.
    #[test]
    fn a_site_whose_cookies_are_not_sealed_is_behind_no_password() {
        let mut sessions = Sessions::new("protected-refused");
        // This program runs no test of that name, and ends.
        let program = std::env::current_exe().expect("this binary's path");
        let args = ["tests", "no such test"].map(OsString::from).to_vec();
        let (file, key) = (
            sessions.file().with_file_name("Cookies"),
            Ok(StoreKey::of_session()),
        );
        let mut cookies = CookieStore::of_program((program, args), file, key, false);
        let mut all = sessions.next(ProtectedSites::at);
        let asked = all.asks(b"one", "bank.test").expect("it is short");
        let seals = || {
            cookies
                .opens("bank.test", Secret::of(&mut [1; 32]))
                .map(|_| ())
        };
        let done = all.puts((&asked, [7; 8]), false, sessions.files(), seals);
        assert!(done.is_err(), "no process of the cookies answers");
        assert!(!all.has("bank.test") && !all.has_password());
        let mut all = sessions.next(ProtectedSites::at);
        assert!(!all.has("bank.test"));
        let done = all.puts((&asked, [7; 8]), false, sessions.files(), || Ok(()));
        assert_eq!(done, Ok(()));
        assert!(sessions.next(ProtectedSites::at).is_locked("bank.test"));
    }
}
