//! Workers that outlive the page that began them (docs/renderer-design.md §12). Each stands in a renderer of its own, which is that of a page
//! (`Visited`) in a window that no tab has, and whose document no script sees: it speaks as the document that made the worker, and asks for the script.
//! Which documents are served by one is the zone's own record. HTML §10.2.6.4 Shared workers and the SharedWorker interface.
//!
//! Residual. Not covered: an `about:blank` in a frame that connects, which speaks as the document around it to the zone and is a client as that. The next
//! diff builds: a renderer that says which ports the documents had that are gone. Absence shows as: a SharedWorker of such a frame that is there until the
//! page goes, and not until the frame does.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use apiclient_messages::ports::Port;
use apiclient_messages::standing::{Connects, Does, Stands, Thrown};
use apiclient_messages::visit::{Input, Opens, Within};
use apiclient_messages::{List, Str};
use apiclient_sandbox::pump::Pump;
use fetch_metadata::Origin;
use url::Url;

use super::ports::End;
use super::replay::Replay;
use super::worker_replay::Past;
use super::{PageId, Root, Solving, State, WindowId, json_object};
use crate::fetch::{DocumentRecord, origin_of_url};
use crate::page_view;
use crate::service_workers::At;
use crate::site::Site;

/// How long one with `extendedLifetime` is there behind its last client: kSharedWorkerDestructionDelay (shared_worker_host.cc, 159.0.8154.112).
const EXTENDED: Duration = Duration::from_mins(5);

/// How long one is there, and does nothing, for a page that the person may go back to: Chrome 159 keeps the page itself so long, with six of a tab at the
/// most (back_forward_cache_impl.cc).
///
/// Residual. Not covered: which pages Chrome does not keep but for those of `is_let_go`, and the sixth of a tab. The next diff builds: such pages, as the session history has them.
/// Absence shows as: a SharedWorker that the page of its origin finds after one that Chrome would have let go, as it was left.
const KEPT: Duration = Duration::from_mins(10);

/// How many bytes are kept for solvers of what came of the streams and the sockets of one.
const HEARD: usize = 64 << 20;

/// How many of them one storage key may have. A page that makes more has its next one fail, as where there is no memory for it.
///
/// A placeholder: what real sites make was not measured.
const MOST: usize = 64;

/// A document that is connected.
#[derive(Clone)]
struct Client {
    of: Root,
    port: Port,
    /// The outermost document of its tab as it connected, and that tab, or none where the person does not come back to that page as it was.
    top: Option<(Root, WindowId)>,
    /// How long it is a client yet, once the tab went from its page to another.
    until: Option<Instant>,
}

/// One that is there.
pub struct Standing {
    /// That of the documents that it is for.
    key: String,
    is_secure: bool,
    of: Stands,
    pub page: PageId,
    clients: Vec<Client>,
    /// The pages of all that ever were.
    pub served: BTreeSet<PageId>,
    /// When it ends, once it has none.
    until: Option<Instant>,
}

impl Standing {
    /// What one is found by: `Stands::address`.
    fn is_for(&self, key: &str, of: &Stands) -> bool {
        self.key == key
            && self.of.address == of.address
            && self.of.name == of.name
            && self.of.is_without_same_site == of.is_without_same_site
    }

    /// Whether who found it may connect: Chrome 159 has the credentials of a classic one count too.
    fn takes(&self, is_secure: bool, of: &Stands) -> bool {
        self.is_secure == is_secure
            && self.of.is_module == of.is_module
            && self.of.credentials == of.credentials
            && self.of.extended_lifetime == of.extended_lifetime
    }
}

#[derive(Default)]
pub struct Workers {
    pub there: Vec<Standing>,
    pub past: Vec<Past>,
}

/// One that is to begin for the document that made it.
pub struct Begins {
    by: Root,
    key: String,
    pub of: Stands,
    pub document: DocumentRecord,
    pub site: Site,
    /// The document's port, and the end that the worker is to have.
    port: Port,
    ends: Vec<End>,
}

impl Begins {
    /// What the document of its renderer has of those around the one that made it.
    pub fn within(&self) -> Option<Within> {
        Some(Within {
            around: List::new(Vec::new())?,
            windows: List::new(Vec::new())?,
            sandbox: self.document.sandbox.into(),
            withheld: self.document.permissions.withheld().parts(),
            is_cross_site: self.document.is_cross_site,
            opens_alone: true,
            site: Str::new(self.site.key())?,
            base: Str::new("")?,
            own: Str::new("")?,
        })
    }
}

/// Whether a document of this record may have such a worker, by the zone's own word for both.
fn may_have(document: &DocumentRecord, of: &Stands) -> bool {
    let own = document.origin();
    let Some(address) = Url::parse(&of.address, None) else {
        return false;
    };
    let is_own = address.scheme() == "data" || origin_of_url(&address) == *own;
    // One that is there needs no script any more, whose address may be revoked by now.
    let is_told = of.script.is_none() || address.scheme() == "blob";
    // A third party asks for no cookies of the first.
    let has_cookies = of.is_without_same_site || !document.is_cross_site;
    !document.is_worker && !matches!(own, Origin::Opaque(_)) && is_own && is_told && has_cookies
}

impl Solving {
    /// A document connects to a worker of its storage key, or to none where it may not. The one that is to begin for that.
    pub fn connects(
        &mut self,
        by: Root,
        to: Connects,
        (document, key): (DocumentRecord, Option<String>),
    ) -> Option<Begins> {
        let Connects { worker: of, port } = to;
        let own = port.port;
        let ends = self.windows.ports.go(by.0, &[port]);
        let site = self.site(by);
        let key = key.filter(|_| may_have(&document, &of) && !ends.is_empty());
        let (Some(key), Some(site)) = (key, site) else {
            self.windows.ports.drops(ends);
            self.is_refused((by, own), None);
            return None;
        };
        let all = &mut self.standing.there;
        if let Some(there) = all.iter_mut().find(|there| there.is_for(&key, &of)) {
            if !there.takes(document.is_secure, &of) {
                self.windows.ports.drops(ends);
                self.is_refused((by, own), None);
                return None;
            }
            there.until = None;
            let page = there.page;
            let place = all.iter().position(|there| there.page == page);
            let client = self.client((by, own));
            let there = &mut self.standing.there[place.expect("just seen")];
            there.clients.push(client);
            there.served.insert(by.0);
            self.is_connected(page, ends);
            return None;
        }
        if all.iter().filter(|there| there.key == key).count() >= MOST {
            self.windows.ports.drops(ends);
            self.is_refused((by, own), None);
            return None;
        }
        Some(Begins {
            by,
            key,
            of,
            document,
            site,
            port: own,
            ends,
        })
    }

    /// Begins that one, with what its document finds, or with none where its renderer cannot open. `room`: how many bytes the machine has left.
    pub fn begins_worker(&mut self, pump: &Pump, begins: Begins, opens: Option<Opens>, room: u64) {
        let Begins {
            by,
            key,
            of,
            document,
            site,
            port,
            ends,
        } = begins;
        let (url, is_secure) = (of.address.to_string(), document.is_secure);
        let opens = opens.filter(|_| self.has_room(by.0, room));
        let reached = self.pages.get(&by.0).map(|page| page.reached);
        let begun = opens.zip(reached).and_then(|(opens, reached)| {
            let is_without_same_site = of.is_without_same_site;
            let page = super::Page {
                document: DocumentRecord {
                    is_without_same_site,
                    ..document
                },
                top_level_site: site,
                opens,
                from: None,
                body: Vec::new(),
                stream: None,
                length: 0,
                is_anew: false,
                is_for_own_site: self.pages[&by.0].is_for_own_site,
                is_unstored: false,
                opener_policy: Default::default(),
                reached,
                is_solved: self.is_solved(by.0),
            };
            let tab = self.windows.tab();
            let begun = self.begin(pump, page, page_view::first([0; 2]), None, (tab, None));
            begun.map_err(|why| crate::refused(&why)).ok()
        });
        eprintln!(
            "[host] @WORKER {}",
            json_object!("url": url, "begins": begun.is_some())
        );
        let Some(page) = begun else {
            self.windows.ports.drops(ends);
            return self.is_refused((by, port), None);
        };
        self.standing.there.push(Standing {
            key,
            is_secure,
            // What it holds is with its renderer now.
            of: Stands {
                script: None,
                policies: List::new(Vec::new()).expect("nothing is no more than there may be"),
                ..of
            },
            page,
            clients: vec![self.client((by, port))],
            served: BTreeSet::from([by.0]),
            until: None,
        });
        let of = self.pages.get_mut(&page).expect("it began");
        if of.is_solved {
            of.replay = Replay::with_room(HEARD);
        }
        self.is_connected(page, ends);
    }

    fn client(&self, (of, port): (Root, Port)) -> Client {
        Client {
            of,
            port,
            top: self
                .top_of(of)
                .filter(|top| !self.is_let_go(*top))
                .zip(self.tab_of(of)),
            until: None,
        }
    }

    /// Whether Chrome 159 does not keep the page of this outermost document: its response says `no-store`, and so does that of a request which a script of
    /// it made, or that of its icon (kJsNetworkRequestReceivedCacheControlNoStoreResource).
    fn is_let_go(&self, (page, document): Root) -> bool {
        let shown = self
            .pages
            .get(&page)
            .and_then(|page| page.roots.get(&document));
        shown.is_some_and(|of| of.is_unstored && of.had_unstored)
    }

    /// The page of this outermost document had an answer that says `no-store`.
    pub fn had_unstored(&mut self, top: Root) {
        let shown = self.pages.get_mut(&top.0);
        if let Some(shown) = shown.and_then(|page| page.roots.get_mut(&top.1)) {
            shown.had_unstored = true;
        }
        if self.is_let_go(top) {
            let clients = self
                .standing
                .there
                .iter_mut()
                .flat_map(|of| &mut of.clients);
            for of in clients.filter(|of| of.top.is_some_and(|(of, _)| of == top)) {
                of.top = None;
            }
        }
    }

    /// The worker of this page has the port from now on.
    fn is_connected(&mut self, page: PageId, ends: Vec<End>) {
        self.freezes(page, false);
        let numbers = self.windows.ports.gives(page, ends);
        for port in numbers.iter().copied() {
            self.has(page, Input::Connects { port });
        }
    }

    fn is_refused(&mut self, ((page, document), port): (Root, Port), thrown: Option<Thrown>) {
        self.tells(page, document, Input::ConnectFails { port, thrown });
    }

    /// Whether the page is there for a worker.
    pub fn is_workers(&self, page: PageId) -> bool {
        self.standing.there.iter().any(|of| of.page == page) || self.service_at(page).is_some()
    }

    /// The renderer of a worker says this of it. That of any other page says nothing by it.
    pub fn worker_does(&mut self, page: PageId, does: Does) {
        let all = &mut self.standing.there;
        let Some(place) = all.iter().position(|of| of.page == page) else {
            return;
        };
        let (thrown, is_over) = match does {
            Does::Closes => return self.ends_worker(place),
            Does::Fails => (None, true),
            Does::Throws { thrown } => (thrown, false),
        };
        for Client { of, port, .. } in all[place].clients.clone() {
            self.is_refused((of, port), thrown.clone());
        }
        if is_over {
            self.ends_worker(place);
        }
    }

    fn ends_worker(&mut self, place: usize) {
        let Standing { page, served, .. } = self.standing.there.remove(place);
        if let Some(of) = self.pages.get_mut(&page) {
            let replay = of.replay.hands_on();
            self.standing.past.push(Past {
                page,
                served,
                replay,
            });
        }
        let tab = self.tab_of((page, super::DOCUMENT));
        self.ends(page);
        if let Some(tab) = tab {
            self.windows.closes(tab);
        }
    }

    /// Ends the shared workers of the site. Its service workers, which are to end too.
    pub fn ends_workers_of(&mut self, site: &Site) -> Vec<At> {
        let is_its = |of: &Solving, page| of.own_site(page).as_ref() == Some(site);
        let next = |of: &Solving| {
            let mut all = of.standing.there.iter();
            all.position(|there| is_its(of, there.page))
        };
        while let Some(place) = next(self) {
            self.ends_worker(place);
        }
        self.services_of(|page| is_its(self, page))
    }

    /// Whether it is a client yet: one that went with the page of its tab is for a while.
    fn is_client(&self, of: &mut Client, now: Instant) -> bool {
        if self.is_there(of.of) {
            return true;
        }
        let is_kept = |(top, tab): &(Root, WindowId)| {
            self.windows.is_there(*tab) && (of.until.is_some() || !self.is_there(*top))
        };
        of.top.as_ref().is_some_and(is_kept) && *of.until.get_or_insert(now + KEPT) > now
    }

    /// The worker does nothing from now on, or goes on.
    fn freezes(&mut self, page: PageId, is_frozen: bool) {
        if let Some(page) = self.pages.get_mut(&page) {
            page.is_frozen = is_frozen;
        }
    }

    /// Ends those that nobody is connected to any more, or whose renderer is gone. When the next one of the former is due.
    pub fn sweeps_workers(&mut self, now: Instant) -> Option<Instant> {
        let mut all = std::mem::take(&mut self.standing.there);
        for of in &mut all {
            of.clients.retain_mut(|client| self.is_client(client, now));
            let is_left = of.clients.iter().all(|client| client.until.is_some());
            self.freezes(of.page, is_left && !of.clients.is_empty());
            if of.clients.is_empty() && of.until.is_none() {
                let extended = if of.of.extended_lifetime {
                    EXTENDED
                } else {
                    Duration::ZERO
                };
                of.until = Some(now + extended);
            }
        }
        all.retain(|of| self.is_live(of.page));
        self.standing.there = all;
        let is_over = |of: &Standing| of.until.is_some_and(|until| until <= now);
        while let Some(place) = self.standing.there.iter().position(is_over) {
            self.ends_worker(place);
        }
        let kept = |of: &Standing| of.clients.iter().filter_map(|client| client.until).min();
        let next = |of: &Standing| of.until.into_iter().chain(kept(of)).min();
        self.standing.there.iter().filter_map(next).min()
    }

    /// Whether the document is shown, and has not heard that it goes.
    pub fn is_there(&self, (page, document): Root) -> bool {
        let Some(page) = self.pages.get(&page) else {
            return false;
        };
        let is_live = page
            .visit
            .as_ref()
            .is_some_and(|of| of.state != State::Ends);
        is_live
            && page.hides.is_none()
            && page.roots.contains_key(&page.outer_of(document))
            && page.stands.is_shown(document)
    }
}
