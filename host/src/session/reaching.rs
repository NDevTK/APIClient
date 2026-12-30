//! Local Network Access §3.3 "Permission": the person is asked before a page of the web has something of this machine or of its network. The answer is the
//! page's in the tab, whatever frame or worker of it asks, as with every other permission.

use apiclient_messages::visit::{Permission, Permitted};
use apiclient_net::address_space::Space;

use super::{Session, TabId};
use crate::fetch::reach::Reaching;
use crate::page_dialog::{self, By, PageDialog};
use crate::permission_store::{self, PermittedOrigin};

/// One that waits for the person.
pub struct Waits {
    of: Reaching,
    what: Permission,
    tab: TabId,
    site: PermittedOrigin,
}

const DENIED: &str = "its server is on this machine or its network, and the site may not reach it";

impl Session {
    /// Has each request go on that reached the machine or its network, or stay, or asks the person about it.
    pub(super) fn reaches_go_on(&mut self) {
        for of in self.zone.take_reaching(&mut self.net) {
            let what = match of.space {
                Space::Loopback => Permission::LoopbackNetwork,
                _ => Permission::LocalNetwork,
            };
            let root = match of.fetch {
                Some(_) => None,
                None => self.solving.root_of_socket(of.send),
            };
            let tab = match of.fetch {
                Some(fetch) => self.tab_of_fetch(fetch),
                None => root.and_then(|root| self.tab_of(root)),
            };
            // A worker that no tab has is asked about by none: what the person said of its own origin holds, as in Chrome 159.
            let site = match tab {
                Some(tab) => self.site_of(tab),
                None => PermittedOrigin::of(of.client.origin()),
            };
            let is_able = of.client.permissions.has(permission_store::name(what));
            let Some(site) = site.filter(|_| is_able) else {
                self.zone.stays(&mut self.net, of.send, DENIED);
                continue;
            };
            let state = self.permits_one(&site, what);
            match (state, tab.filter(|_| !self.views.is_empty())) {
                (Permitted::Allowed, _) => self.net.goes_on(of.send),
                (Permitted::Asks, Some(tab)) => self.reaching.push(Waits {
                    of,
                    what,
                    tab,
                    site,
                }),
                _ => self.zone.stays(&mut self.net, of.send, DENIED),
            }
        }
        self.asks_for_network();
    }

    /// Has those that wait go by what the person said by now, and asks about the next of the others.
    fn asks_for_network(&mut self) {
        let mut waits = std::mem::take(&mut self.reaching);
        waits.retain(|one| {
            if !self.zone.is_reaching(&one.of) {
                return false;
            }
            match self.permits_one(&one.site, one.what) {
                Permitted::Asks if self.site_of(one.tab).as_ref() == Some(&one.site) => true,
                Permitted::Allowed => {
                    self.net.goes_on(one.of.send);
                    false
                }
                Permitted::Asks | Permitted::Blocked => {
                    self.zone.stays(&mut self.net, one.of.send, DENIED);
                    false
                }
            }
        });
        for tab in self.tabs.tabs() {
            let its = |of: &&Waits| of.tab == tab;
            let asked = match self.tabs[tab].dialog.as_ref().map(|of| of.by) {
                Some(By::Permission(None, what)) => Some(what),
                Some(_) => continue,
                None => None,
            };
            if let Some(what) = asked {
                // Nobody waits for the answer.
                if !waits.iter().filter(its).any(|of| of.what == what) {
                    self.tabs[tab].dialog = None;
                    self.is_changed(tab);
                }
                continue;
            }
            let next = waits.iter().find(its);
            let Some(one) = next.filter(|_| self.tabs[tab].leaving.is_none()) else {
                continue;
            };
            let shown = page_dialog::asks_for(one.what, &one.site);
            let mut dialog = PageDialog::of(shown, By::Permission(None, one.what));
            dialog.origin = Some(one.site.clone());
            self.shows_dialog(tab, dialog);
        }
        self.reaching = waits;
    }

    /// The person closed the question of this tab without an answer: what waited does not go.
    pub(super) fn reaches_nothing(&mut self, tab: TabId, what: Permission) {
        let its = |of: &mut Waits| of.tab == tab && of.what == what;
        let gone: Vec<Waits> = self.reaching.extract_if(.., its).collect();
        for one in gone {
            self.zone.stays(&mut self.net, one.of.send, DENIED);
        }
    }
}
