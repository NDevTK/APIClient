//! What the session does for the sites behind the person's password (protected_sites.rs): it asks for that in a box of the browser's own, has the stores
//! seal and open by the keys that come of it, and locks a site once no tab has it any more. What it had of the site in memory goes with that:
//! its pages and their solvers, what those stated, what servers answered, the credentials that they were given, the downloads that are over, and the
//! connections by which a server would know the browser again. Its workers end too, and hold no site open: nobody sees them.
//!
//! What stays: an open tab and one that may be had again, each at the site's first page without a title; a download that still comes, which the person
//! asked for, and each file that came, which is theirs; and what the person decided about the site, its zoom, its permissions and its marker.
//!
//! Residual. Not covered: this process' own memory where any of that stood, and the password as the person wrote it, which is overwritten only where it
//! left the box. The next diff builds: pages of this process that no other program reads, where the system has such. Absence shows as: words of a
//! locked site in a dump of the browser's memory.

use std::sync::mpsc::{Receiver, TryRecvError};

use apiclient_cookies::{CookieStore, password};
use apiclient_messages::password::{Answers, Asks, Keys};
use apiclient_sandbox::secret::Secret;
use apiclient_seal::Lock;
use crypto::mem::openssl_cleanse;

use super::*;

/// What a password is tried for.
pub(super) struct Tried {
    tab: TabId,
    what: Locks,
    asks: Asks,
    answers: Receiver<Result<Answers, String>>,
}

const WRONG: &str = "That is not the password.";

/// How long a site waits for the answers to what its pages sent as they went, before it locks: kDefaultDisconnectedKeepAliveURLLoaderTimeout of
/// Chromium's keep_alive_url_loader.cc (159.0.8154.112).
const LINGERS: Duration = Duration::from_secs(30);

/// The key of a store, of which nothing else stays here.
fn secret(words: &[u32; 8]) -> Secret {
    let mut key = [0; 32];
    for (four, word) in key.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *four = word.to_le_bytes();
    }
    Secret::of(&mut key)
}

/// What a site keeps is behind the key of the password from now on, or was, and is open by it. The cookies are the first, which alone can refuse: the
/// others are as they were then.
fn opens_stores(
    (cookies, local, sites): (&mut CookieStore, &mut LocalStorage, &mut SiteStore),
    host: &str,
    keys: &Keys,
) -> Result<(), String> {
    if !cookies.opens(host, secret(&keys.cookies))? {
        return Err("What it keeps is damaged and does not open by the password.".into());
    }
    local.locks(host, Lock::Opens(secret(&keys.local_storage)));
    sites.locks(host, Lock::Opens(secret(&keys.site_storage)));
    Ok(())
}

/// Those of a host, which one password opens.
pub(super) fn sites(host: &str) -> [Site; 2] {
    ["https", "http"].map(|scheme| Site::kept(&format!("{scheme}://{host}")))
}

impl Session {
    /// The site of the page in the tab, as it would be behind the password.
    fn host_of(&self, tab: TabId) -> Option<String> {
        self.own_site(tab)?.host().map(str::to_owned)
    }

    /// Asks the person in a box, whose first words are `why`.
    pub(super) fn asks_password(&mut self, tab: TabId, what: Locks, site: String, why: &str) {
        let count = match what {
            Locks::Protects => self.visited.count_of(&site),
            Locks::Now => self.tabs_of(&site).len(),
            Locks::Frees | Locks::Opens => 0,
        };
        let has_password = self.zone.protected.has_password();
        let shown = page_dialog::locks(what, &site, (count, has_password), why);
        let stopped = self.tabs[tab].dialog.take().and_then(|of| of.stopped);
        let mut dialog = PageDialog::of(shown, By::Lock(what));
        (dialog.stopped, dialog.site) = (stopped, Some(site));
        self.shows_dialog(tab, dialog);
    }

    /// The person pressed a row of the box about the site of the tab that is of this file.
    pub(super) fn turns_lock(&mut self, tab: TabId, row: SiteRow, was_on: bool) {
        let Some(site) = self.host_of(tab) else {
            return;
        };
        let what = match row {
            SiteRow::LocksNow => Locks::Now,
            _ if was_on => Locks::Frees,
            _ => Locks::Protects,
        };
        self.asks_password(tab, what, site, "");
    }

    /// The person answers such a box, with these words in its fields.
    pub(super) fn answers_lock(
        &mut self,
        tab: TabId,
        (what, is_ok): (Locks, bool),
        (site, stopped): (String, Option<Stopped>),
        written: Vec<String>,
    ) {
        let mut written = written.into_iter().map(String::into_bytes);
        let (mut word, mut again) = (written.next(), written.next());
        let is_same = again.is_none() || word == again;
        let is_empty = word.as_ref().is_some_and(Vec::is_empty);
        let asks = word
            .as_deref()
            .filter(|_| is_ok && is_same && !is_empty)
            .and_then(|word| self.zone.protected.asks(word, &site));
        for word in word.iter_mut().chain(&mut again) {
            openssl_cleanse(word);
        }
        if !is_ok {
            return;
        }
        if what == Locks::Now {
            return self.locks_now(&site);
        }
        let why = match (&asks, self.trying.is_some()) {
            (_, true) => "Another password is tried now. Do that again in a moment.",
            (Some(_), false) => "One moment\u{2026}",
            (None, _) if is_empty => "Write a password.",
            (None, _) if !is_same => "The two are not the same.",
            (None, _) => "That is too long.",
        };
        self.asks_password(tab, what, site, why);
        let dialog = self.tabs[tab].dialog.as_mut().expect("it was just shown");
        dialog.stopped = stopped;
        if let (Some(asks), None) = (asks, &self.trying) {
            // Nobody writes into it until the answer is there.
            dialog.shown.fields.clear();
            let answers = password::asks(asks.clone(), self.pump.waker());
            self.trying = Some(Tried {
                tab,
                what,
                asks,
                answers,
            });
        }
    }

    /// Takes the answer for the password that is tried, and locks what no tab has any more. When the next of these is due.
    pub(super) fn locks_go_on(&mut self, now: Instant) -> Option<Instant> {
        let answer = match self.trying.as_ref().map(|of| of.answers.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => None,
            Some(Ok(answer)) => Some(answer),
            Some(Err(TryRecvError::Disconnected)) => Some(Err("nobody answered".to_owned())),
        };
        if let Some(answer) = answer {
            let tried = self.trying.take().expect("it was just asked");
            self.was_tried(tried, answer);
        }
        let open: Vec<String> = self.zone.protected.open().map(str::to_owned).collect();
        self.lingers.retain(|site, _| open.contains(site));
        for site in open {
            // Whoever goes there again is told that it is locked, and so it is then.
            let is_in_use = self.is_in_use(&site);
            let is_over = match self.lingers.get(&site) {
                Some(until) => is_in_use || *until <= now,
                None => false,
            };
            if is_over || !is_in_use && !self.is_asked_yet(&site) {
                self.locks(&site);
            } else if !is_in_use && !self.lingers.contains_key(&site) {
                self.zone.protected.is_left(&site);
                self.lingers.insert(site, now + LINGERS);
            }
        }
        self.lingers.values().min().copied()
    }

    /// Whether a page of the site asked for something as it went that is on its way.
    fn is_asked_yet(&self, host: &str) -> bool {
        self.waiting.iter().any(|(fetch, then)| {
            let goes_on = matches!(then, Then::Solving(owed) if owed.is_keepalive() && owed.visits().is_some());
            (goes_on || self.orphans.contains_key(fetch)) && self.zone.is_of_site(*fetch, host)
        })
    }

    fn was_tried(&mut self, tried: Tried, answer: Result<Answers, String>) {
        let site = tried.asks.site.to_string();
        // The person may have done something else meanwhile.
        let own = self.tabs.get_mut(tried.tab);
        let dialog = own.and_then(|own| {
            let own = &mut own.dialog;
            own.take_if(|of| of.by == By::Lock(tried.what) && of.site.as_ref() == Some(&site))
        });
        let Some(dialog) = dialog else {
            return;
        };
        let why = match answer {
            Ok(Answers::Keys { check, keys }) => match tried.what {
                Locks::Protects => self.protects(&tried, check, &keys),
                Locks::Frees => self.frees(&site),
                Locks::Opens => self.opens_site(&site, &keys),
                Locks::Now => unreachable!("no password is asked for that"),
            },
            Ok(Answers::Wrong) => Err(WRONG.to_owned()),
            Ok(Answers::Memory) => Err(
                "There is not enough memory for that now. Close something and try again.".into(),
            ),
            Err(why) => Err(format!("The password could not be tried: {why}.")),
        };
        self.is_changed(tried.tab);
        match why {
            Ok(()) => {
                if let Some(of) = dialog.stopped.filter(|_| tried.what == Locks::Opens) {
                    self.goes_on_to(tried.tab, of.to.as_str());
                }
            }
            Err(why) => {
                self.asks_password(tried.tab, tried.what, site, &why);
                if let Some(own) = &mut self.tabs[tried.tab].dialog {
                    own.stopped = dialog.stopped;
                }
            }
        }
    }

    /// To where the person was going, or to the entry that the tab stands at already.
    fn goes_on_to(&mut self, tab: TabId, address: &str) {
        let history = &mut self.tabs[tab].history;
        let is_there = history.current_url() == Some(address);
        match history.again().filter(|_| is_there) {
            Some((navigation, entry)) => {
                let who = (navigation, Whose::Person);
                self.load(tab, entry, CacheMode::Default, who, None);
            }
            None => self.navigate(tab, address),
        }
    }

    fn protects(&mut self, tried: &Tried, check: [u32; 8], keys: &Keys) -> Result<(), String> {
        let host = tried.asks.site.to_string();
        let sites = sites(&host);
        let was_isolated = sites.iter().any(|site| self.zone.isolation.has(site));
        let stores = (&mut self.zone.cookies, &mut self.local, &mut self.sites);
        let asked = (&tried.asks, check);
        (self.zone.protected).puts(asked, was_isolated, &self.profile_files, || {
            opens_stores(stores, &host, keys)
        })?;
        self.site_data = None;
        for site in &sites {
            self.zone.isolation.isolates(site, true);
        }
        self.visited.forgets_site(&host);
        self.kept.changes(Instant::now());
        // Whoever has a hold on its pages lost that.
        self.walled.extend(sites);
        self.are_changed();
        Ok(())
    }

    fn opens_site(&mut self, host: &str, keys: &Keys) -> Result<(), String> {
        let stores = (&mut self.zone.cookies, &mut self.local, &mut self.sites);
        opens_stores(stores, host, keys)?;
        self.site_data = None;
        // What was asked while it was locked found nothing.
        self.serving
            .forgets(|key| site_data_page::is_of(key, Some(host)));
        self.zone.protected.opens(host);
        Ok(())
    }

    /// The stores have all of it in the open before the list says so, as they were behind it first (`ProtectedSites::puts`).
    fn frees(&mut self, host: &str) -> Result<(), String> {
        self.zone.cookies.closes(host, true)?;
        self.local.locks(host, Lock::Goes);
        self.sites.locks(host, Lock::Goes);
        // An error is a thread that has ended, behind all that it was told.
        let _ = self.sites.lists().recv();
        self.is_protected_no_more(host);
        Ok(())
    }

    /// What the site keeps goes behind this, which has the stores free of its lock first where it is open.
    pub(super) fn removes_protection(&mut self, host: &str) {
        if self.zone.protected.is_shut(host) || self.frees(host).is_err() {
            self.is_protected_no_more(host);
        }
    }

    /// It is isolated only if it was before.
    fn is_protected_no_more(&mut self, host: &str) {
        if self.zone.protected.frees(host) == Some(false) {
            for site in sites(host) {
                self.zone.isolation.isolates(&site, false);
            }
        }
        self.site_data = None;
        self.are_changed();
    }

    /// Whether the tab shows the site or something in it, goes there, or came from it to sign in elsewhere.
    fn has_site(&self, (tab, of): (TabId, &Tab), host: &str) -> bool {
        let is_its = |site: &Site| site.host() == Some(host);
        let is_there = of.solved.is_some() || of.history.is_loading();
        let is_at = |address: &str| site::is_at(address, host);
        is_there && (of.history.current_url().is_some_and(is_at) || is_at(&of.loads))
            || self.zone.isolation.came_from(tab).is_some_and(is_its)
            || self.solving.sites_in(of.window).iter().any(is_its)
    }

    fn tabs_of(&self, host: &str) -> Vec<TabId> {
        let tabs = self.tabs.all().filter(|of| self.has_site(*of, host));
        tabs.map(|(tab, _)| tab).collect()
    }

    fn is_in_use(&self, host: &str) -> bool {
        let is_coming = |of: &Follows| {
            let site = Site::of_origin(of.document.record.origin());
            site.host() == Some(host)
        };
        self.next.iter().any(is_coming)
            || self.tabs.all().any(|of| self.has_site(of, host))
            || self.solving.visits_site(host)
    }

    /// Every site that is open locks.
    pub(super) fn locks_all(&mut self) {
        let open: Vec<String> = self.zone.protected.open().map(str::to_owned).collect();
        open.iter().for_each(|site| self.locks_now(site));
    }

    /// Ends the pages of the site without a word of theirs. Their tabs stay, each at the first page of the site, and ask for the password.
    fn locks_now(&mut self, host: &str) {
        let all = self.tabs_of(host);
        for tab in &all {
            self.unload(*tab);
            let of = &mut self.tabs[*tab];
            of.window = self.solving.parts(of.window);
        }
        self.locks(host);
        for tab in all {
            let address = self.tabs[tab].history.current_url().map(str::to_owned);
            if let Some(address) = address {
                self.goes_on_to(tab, &address);
            }
        }
    }

    /// Nothing of the site stays here but sealed.
    fn locks(&mut self, host: &str) {
        let is_its = |key: &str| site_data_page::is_of(key, Some(host));
        self.lingers.remove(host);
        // Before the cookies go: what waits here yet would leave without them, and an answer would bring others.
        let mut files = Vec::new();
        for fetch in self.zone.ends_fetches_of(&mut self.net, host) {
            match self.waiting.remove(&fetch) {
                Some(Then::Solving(owed)) => self.solving.cancelled(owed),
                Some(Then::File { address, sites, .. }) => files.push((address, sites)),
                _ => {}
            }
        }
        // Its workers go before the renderers that they are in.
        self.serving.forgets(is_its);
        self.acts_of_workers();
        self.solving.ends_site(host);
        // An error is a process that ended, and the next one has not the key.
        let _ = self.zone.cookies.closes(host, false);
        self.local.locks(host, Lock::Closes);
        self.sites.locks(host, Lock::Closes);
        // Behind the lock: whoever waits for its turn is to find nothing there.
        self.databases_end(&is_its);
        self.zone.protected.closes(host);
        let is_document = |number: usize| {
            let of: Option<&Speaker> = self.speakers.get(number);
            of.is_some_and(|of| of.top_level_site.host() == Some(host))
        };
        self.store.forgets(is_its, is_document);
        self.downloads.forgets(host);
        for (address, sites) in files {
            let why = "the site was locked before its server answered";
            self.downloads.fails((&address, sites), why);
        }
        for view in self.views.values_mut() {
            view.panel_page.forgets();
        }
        self.zone.forgets_site(host);
        self.net.forgets();
        for tab in self.tabs.tabs() {
            let tab = &mut self.tabs[tab];
            tab.history.forgets(host);
            tab.session.removes(&is_its);
            tab.icon.forgets(host);
        }
        for tab in self.closed.iter_mut().flat_map(|of| &mut of.tabs) {
            tab.history.forgets(host);
            tab.session.removes(&is_its);
        }
        self.kept.changes(Instant::now());
        self.site_data = None;
        eprintln!("[host] @LOCKS");
        self.are_changed();
    }
}
