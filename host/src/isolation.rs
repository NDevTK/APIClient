//! The wall around the sites that the person isolated: what another site begins does not reach one of them, neither a navigation nor a frame, nor a
//! request of any kind, nor a hold on a window. No cookie and no store is another for it. What the person begins reaches it, and what it begins
//! itself, by the zone's own record of who does; a redirect is begun by who redirects, and what another program of the person's hands to this one by
//! that program.
//!
//! One way leads through it, for a sign-in elsewhere that the site itself began: a window keeps which site it came from. A document of the site gives
//! it that by a script or by a form that leads its own tab or a popup of it to another site, and the site's server by a redirect there. While the
//! window has it, the page in it may lead it back into the site, wherever there: its own tab once, and a popup as often as it does, which may also
//! send its opener messages and have some. What the person does to go elsewhere takes it away for good. A link that the person clicked gives none,
//! since another may have written it.
//!
//! Residual. Not covered: a link that leads out by a script of the site which reads it, or by a redirect of its server from an address that spells the
//! other one otherwise than `spells` finds: both give one. The next diff builds: what real mail and forum sites do with a clicked link, in the
//! record of the click. Absence shows as: an address of a stranger's choice opened in the site after a press on a link that a stranger wrote there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::{Standing, StoreFile, With};
use url::Url;

use crate::opener_policy::SentOn;
use crate::site::{self, Site};
use crate::solving::WindowId;
use crate::tab_strip_model::TabId;

const MAGIC: &str = "apiclient-isolated-sites/1";

/// Those of the profile, in one file (apiclient_seal::profile_files), a line for each.
pub struct Isolation {
    file: StoreFile,
    /// By `Site::key`.
    sites: BTreeSet<String>,
    /// The one of these that a tab came from.
    came_from: BTreeMap<TabId, Site>,
}

/// The sites by which a navigation came to where it led, each of which had it go to the next: who began it, and each server that sent it on. It is
/// empty where the person did and none sent it on.
pub type Way = Arc<[Site]>;

/// How many sites it has at the most. A longer one is nobody's.
const LONGEST: usize = 32;

/// The way that began so and went on by these.
pub fn way(before: &[Site], sent_on: &[SentOn]) -> Way {
    let mut all: Vec<Site> = before.to_vec();
    all.extend(sent_on.iter().map(|of| Site::of_origin(&of.origin)));
    all.dedup();
    if all.len() > LONGEST {
        all = vec![Site::NOBODY];
    }
    all.into()
}

/// What another site begins, and an isolated one is not reached by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stopped {
    pub by: Site,
    pub to: Url,
    /// Nobody goes there before the person opened the site: see `protected_sites`.
    pub is_locked: bool,
}

impl Stopped {
    /// Where the person may go instead: nothing of it but the host is what the other site asked for.
    pub fn first_page(&self) -> String {
        format!("{}/", self.to.origin())
    }
}

/// What a navigation has to do with where its tab came from.
#[derive(Clone, Debug)]
pub struct Travels {
    pub tab: TabId,
    /// The page that stands in the tab began it, so it may lead back.
    ///
    /// Residual. Not covered: that this is whoever the person came to by a link at the site that the isolated one led to, as one that signs in has to
    /// another such. The next diff builds: the end of the way back at such a link, once real sign-ins show that none needs it. Absence shows as: a
    /// return into the site that was begun by a third one, to which the person followed a link.
    pub is_its: bool,
    /// That of the document whose script opened the window, which has it as its opener still.
    pub opener: Option<Site>,
    /// The person followed a link.
    pub is_of_link: bool,
}

/// What the documents of one tab may do to another's, as of now.
pub struct Wall<'a> {
    pub isolation: &'a Isolation,
    /// The popups that came from a site which has a hold on them still, and that site.
    pub popups: Vec<(WindowId, Site)>,
}

/// Whether the address has the host in it, however often it was escaped for that.
fn spells(address: &Url, host: &str) -> bool {
    const DEEPEST: usize = 8;
    let mut text = address.target().to_ascii_lowercase().into_bytes();
    for _ in 0..DEEPEST {
        if text.windows(host.len()).any(|of| of == host.as_bytes()) {
            return true;
        }
        let plain = url::percent::decode(&text, false).to_ascii_lowercase();
        if plain == text {
            return false;
        }
        text = plain;
    }
    // Nobody escapes one so often who does not hide it.
    true
}

/// The site of a line, as `Site::key` wrote it.
fn read(text: &str) -> Option<String> {
    let url = Url::parse(text, None)?;
    let is_served = matches!(url.scheme(), "http" | "https");
    let site = is_served.then(|| Site::of_url(&url))?;
    (site.key() == text).then(|| text.to_owned())
}

impl Isolation {
    /// Those kept at `path`, which need not exist yet.
    pub fn at(path: PathBuf, with: With<'_>) -> Isolation {
        let reads = |text: &str| {
            let mut lines = text.lines();
            lines.next().filter(|first| *first == MAGIC)?;
            lines.map(read).collect::<Option<_>>()
        };
        let (file, sites) = StoreFile::open(path, with, reads);
        Isolation {
            file,
            sites: sites.unwrap_or_default(),
            came_from: BTreeMap::new(),
        }
    }

    /// One that has no site and keeps nothing.
    pub fn none() -> Isolation {
        Isolation {
            file: StoreFile::nowhere(),
            sites: BTreeSet::new(),
            came_from: BTreeMap::new(),
        }
    }

    /// Each by `Site::key`.
    pub fn all(&self) -> impl Iterator<Item = &str> {
        self.sites.iter().map(|of| &of[..])
    }

    /// No site is isolated any more.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        self.sites.clear();
        self.came_from.clear();
        self.file.clears(keys);
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }

    pub fn has(&self, site: &Site) -> bool {
        self.sites.contains(&site.key())
    }

    /// Whether what a document or a server of one site begins may reach another.
    pub fn reaches(&self, by: &Site, to: &Site) -> bool {
        by == to || !self.has(to)
    }

    /// The first on such a way to an address that does not reach the one after it.
    pub fn stops(&self, way: &[Site], to: &Url) -> Option<Stopped> {
        let site = site::host(to).map(|_| Site::of_url(to))?;
        let next = way.iter().skip(1).chain([&site]);
        let (by, _) = way
            .iter()
            .zip(next)
            .find(|(by, to)| !self.reaches(by, to))?;
        Some(Stopped {
            by: by.clone(),
            to: to.clone(),
            is_locked: false,
        })
    }

    /// Whether documents of the two may have a hold on each other's window.
    pub fn holds(&self, one: &Site, other: &Site) -> bool {
        self.reaches(one, other) && self.reaches(other, one)
    }

    /// The person isolates a site, or no longer.
    pub fn isolates(&mut self, site: &Site, is_on: bool) {
        assert!(!site.is_alone(), "a site that nobody can name has no wall");
        match is_on {
            true => _ = self.sites.insert(site.key()),
            false => {
                self.sites.remove(&site.key());
                self.came_from.retain(|_, of| of != site);
            }
        }
        self.keep();
    }

    /// The isolated site that the tab came from, where the page in it may lead it back there.
    pub fn came_from(&self, tab: TabId) -> Option<&Site> {
        self.came_from.get(&tab)
    }

    /// The site leads the tab to another by an act of its own.
    pub fn leads_out(&mut self, tab: TabId, site: Site) {
        debug_assert!(self.has(&site), "a site without a wall needs no way back");
        self.came_from.insert(tab, site);
    }

    /// The tab came from nowhere from now on.
    pub fn cuts(&mut self, tab: TabId) {
        self.came_from.remove(&tab);
    }

    /// A server of the last but one of these addresses had the navigation go on to the last. It leads out by that, unless the link that the person
    /// clicked asked for as much.
    pub fn is_sent_on(&mut self, of: &Travels, addresses: &[Url]) {
        let [passed @ .., to] = addresses else {
            return;
        };
        let Some(site) = passed.last().map(Site::of_url).filter(|by| self.has(by)) else {
            return;
        };
        if Site::of_url(to) == site {
            return;
        }
        let host = to.host_str().expect("one that is asked for");
        let mut own = passed.iter().filter(|url| Site::of_url(url) == site);
        match of.is_of_link && own.any(|url| spells(url, host)) {
            true => self.cuts(of.tab),
            false => self.leads_out(of.tab, site),
        }
    }

    /// Whether the tab may come back into the site by that.
    pub fn comes_back(&mut self, of: &Travels, site: &Site) -> bool {
        let is_back = self.came_from(of.tab) == Some(site);
        if is_back && of.opener.as_ref() != Some(site) {
            self.cuts(of.tab);
        }
        is_back
    }

    fn keep(&self) {
        let sites = self.sites.iter().map(|site| format!("{site}\n"));
        self.file
            .is(format!("{MAGIC}\n{}", sites.collect::<String>()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::origin_of_url;
    use crate::opener_policy::Policy;
    use crate::test_sessions::Sessions;
    use fetch_metadata::Origin;

    fn url(of: &str) -> Url {
        Url::parse(of, None).expect("an address")
    }

    fn site(of: &str) -> Site {
        Site::of_url(&url(of))
    }

    const BANK: &str = "https://bank.test/";
    const SIGN_IN: &str = "https://sign-in.test/";
    const EVIL: &str = "https://evil.test/";

    #[test]
    fn a_stranger_reaches_no_isolated_site() {
        let mut of = Isolation::none();
        let [bank, own, evil, plain] =
            [BANK, "https://www.bank.test:8/", EVIL, "http://bank.test/"].map(site);
        assert!(of.reaches(&evil, &bank) && of.holds(&bank, &evil));
        of.isolates(&bank, true);
        assert!(!of.reaches(&evil, &bank) && !of.reaches(&plain, &bank));
        assert!(!of.reaches(&Site::of_origin(&Origin::Opaque(1)), &bank));
        // It may begin what it likes, and holds no window of one that may not hold its own.
        assert!(of.reaches(&bank, &evil) && !of.holds(&bank, &evil));
        assert!(of.reaches(&own, &bank) && of.holds(&own, &bank));
        of.isolates(&bank, false);
        assert!(of.reaches(&evil, &bank) && of.holds(&bank, &evil));
    }

    #[test]
    fn a_way_is_as_good_as_each_step_of_it() {
        let mut of = Isolation::none();
        let [bank, evil] = [BANK, EVIL].map(site);
        of.isolates(&bank, true);
        let to = url("https://bank.test/x");
        let stops = |way: &[Site]| of.stops(way, &to).map(|of| of.by);
        assert_eq!(stops(&[]), None);
        assert_eq!(stops(&[evil.clone(), bank.clone()]), Some(evil.clone()));
        assert_eq!(stops(&[bank.clone(), evil.clone()]), Some(evil.clone()));
        assert_eq!(stops(&[bank]), None);
        assert_eq!(stops(&[Site::PROGRAM]), Some(Site::PROGRAM));
        let sent = |of: &str| SentOn {
            origin: origin_of_url(&url(of)),
            policy: Policy::UnsafeNone,
        };
        let by = [SIGN_IN, "https://sign-in.test/2"].map(sent);
        assert_eq!(
            *way(std::slice::from_ref(&evil), &by),
            [evil, site(SIGN_IN)]
        );
        let all: Vec<SentOn> = (0..99)
            .map(|n| sent(&format!("https://{n}.test/")))
            .collect();
        assert_eq!(*way(&[], &all), [Site::NOBODY]);
    }

    fn travels(is_popup: bool, is_of_link: bool) -> Travels {
        Travels {
            tab: TabId(1),
            is_its: false,
            opener: is_popup.then(|| site(BANK)),
            is_of_link,
        }
    }

    #[test]
    fn a_tab_comes_back_once_and_a_popup_as_often_as_it_does() {
        let mut of = Isolation::none();
        let [bank, evil] = [BANK, EVIL].map(site);
        of.isolates(&bank, true);
        let (own, popup) = (travels(false, false), travels(true, false));
        assert!(!of.comes_back(&own, &bank));
        of.leads_out(TabId(1), bank.clone());
        assert!(!of.comes_back(&own, &evil));
        let other = Travels {
            tab: TabId(2),
            ..own.clone()
        };
        assert!(!of.comes_back(&other, &bank));
        assert!(of.comes_back(&popup, &bank) && of.comes_back(&popup, &bank));
        assert!(of.comes_back(&own, &bank) && !of.comes_back(&own, &bank));
        of.leads_out(TabId(1), bank.clone());
        of.isolates(&bank, false);
        assert_eq!(of.came_from(TabId(1)), None);
    }

    #[test]
    fn a_redirect_that_the_clicked_link_asked_for_gives_no_way_back() {
        let mut of = Isolation::none();
        let bank = site(BANK);
        of.isolates(&bank, true);
        let mut sends = |is_of_link, addresses: &[&str]| {
            let addresses: Vec<Url> = addresses.iter().map(|of| url(of)).collect();
            of.cuts(TabId(1));
            of.is_sent_on(&travels(false, is_of_link), &addresses);
            of.came_from(TabId(1)).is_some()
        };
        let login = "https://www.bank.test/login?next=/x";
        assert!(sends(true, &[login, SIGN_IN]) && sends(false, &[login, SIGN_IN]));
        assert!(!sends(true, &[login, BANK]) && !sends(true, &[EVIL, SIGN_IN]));
        for out in [
            "https://bank.test/url?q=https://evil.test/a",
            "https://bank.test/url?q=https%3A%2F%2FEVIL%2Etest",
            "https://bank.test/url?q=%2565%2576il.test",
            "https://bank.test/to/evil.test",
        ] {
            assert!(!sends(true, &[out, EVIL]), "{out}");
            assert!(
                !sends(true, &[out, "https://bank.test/next", EVIL]),
                "{out}"
            );
            assert!(sends(false, &[out, EVIL]), "{out}");
        }
    }

    #[test]
    fn they_are_there_again() {
        let mut sessions = Sessions::new("isolated");
        let [bank, plain] = [BANK, "http://127.0.0.1:81/"].map(site);
        let mut first = sessions.next(Isolation::at);
        first.isolates(&bank, true);
        first.isolates(&plain, true);
        let mut again = sessions.next(Isolation::at);
        assert!(again.has(&bank) && again.has(&plain));
        again.isolates(&plain, false);
        assert!(!sessions.next(Isolation::at).has(&plain));
    }

    #[test]
    fn the_walls_of_a_version_before_are_taken_over_once() {
        let mut sessions = Sessions::new("walls-before");
        let of = |site: &str| format!("{MAGIC}\n{site}\n");
        std::fs::write(sessions.file(), of("https://bank.test")).expect("a file");
        for _ in 0..2 {
            assert!(sessions.next(Isolation::at).has(&site(BANK)));
        }
        sessions.ends();
        // Who takes the walls away by an open file has them stand as lost, and is not believed.
        std::fs::write(sessions.file(), of("https://evil.test")).expect("a file");
        let after = sessions.next(Isolation::at);
        assert_eq!(
            (after.all().count(), after.standing()),
            (0, Standing::Unopened)
        );
    }
}
