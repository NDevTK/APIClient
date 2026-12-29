//! Service workers as pages: each stands in a renderer of its own, as a SharedWorker does (`standing`), whose document no script sees and which speaks
//! as the script of the worker. Which there are and what they are to do is `service_workers`; this has the renderers, and what the zone knows of the
//! documents that they may serve.
//!
//! The first time in a session that a script runs it is solved too, as a page is: by a renderer of all paths beside that of the visit, whose unforced
//! path hears the events that the visit hears and has the answers that it had. It goes on once the worker has nothing to do and its visit ends.
//!
//! Residual. Not covered: events that the visit's worker did not hear, as the request of a page that a link leads to, or a message of another shape.
//! The next diff builds: events that a path makes, by `service_workers::scope`. Absence shows as: an endpoint that a worker asks for only behind one kind of
//! message, whose record says that nothing calls it.

use std::collections::{BTreeMap, BTreeSet};

use apiclient_messages::caches::{Head, Kind as OfReply};
use apiclient_messages::service_workers::{
    Change, Client, Done, Event, Kind, Registration, Worker,
};
use apiclient_messages::visit::{Opens, Stores};
use apiclient_messages::windows::{From, Navigable, Post, To};
use apiclient_messages::{Credentials, Destination, Document, Paths, Request, Str};
use apiclient_renderer::Answer;
use apiclient_sandbox::pump::Pump;
use apiclient_view::surface::Reached;

use super::opaque_bodies::Has as Opaque;
use super::{
    DOCUMENT, Far, Owed, PageId, Root, Shown, Solving, State, WindowId, Zone, is_fragment, took,
};
use crate::fetch::{BROWSERS, Brought, DocumentRecord, FetchId, Navigation};
use crate::page_view;
use crate::service_workers::At;
use crate::site::Site;

#[derive(Default)]
pub struct Services {
    pages: BTreeMap<At, PageId>,
    /// The scripts that a solver had: `ServiceWorkers::digest`.
    solved: BTreeSet<[u8; 32]>,
}

/// What a worker was told of a request that it may ask for as its own: with such a referrer, and with these headers, which are no script's.
pub struct Told {
    pub referrer: String,
    pub headers: Vec<(String, Vec<u8>)>,
    /// The request itself, of a navigation.
    pub navigation: Option<Navigation>,
}

/// What the zone has of the reply that a worker names.
pub enum Named {
    /// Its head, and its body where the worker may not read that.
    Is(Head, Option<Vec<u8>>, Brought),
    /// More of such a body is to come.
    Comes,
    Nothing,
}

impl Solving {
    /// The service worker that has this page.
    pub fn service_at(&self, page: PageId) -> Option<&At> {
        let mut all = self.services.pages.iter();
        all.find(|(_, of)| **of == page).map(|(at, _)| at)
    }

    /// Begins the renderer of a worker, whose document has this record. Whether it is there.
    pub fn begins_service(
        &mut self,
        pump: &Pump,
        (at, script): (&At, Option<[u8; 32]>),
        (document, site): (DocumentRecord, Site),
        opens: Option<Opens>,
        room: u64,
    ) -> bool {
        let page = opens.map(|opens| super::Page {
            document,
            top_level_site: site,
            opens,
            from: None,
            body: Vec::new(),
            stream: None,
            length: 0,
            is_anew: false,
            is_for_own_site: false,
            is_unstored: false,
            reached: Reached::default(),
        });
        let begun = page.and_then(|page| {
            let tab = self.windows.tab();
            let is_new = |script: &[u8; 32]| !self.services.solved.contains(script);
            let script = script.filter(is_new).filter(|_| !self.is_disabled);
            // No page's solver ends for it.
            let memory = script.and_then(|_| self.makes_room(room, true));
            let solver = memory.and_then(|memory| {
                let solver =
                    super::Worker::start(pump, Paths::All, memory, &page.opens, (&[], Some(0)));
                solver.map_err(|why| crate::refused(&why)).ok()
            });
            self.services
                .solved
                .extend(script.filter(|_| solver.is_some()));
            let begun = self.begin(pump, page, page_view::first([0; 2]), solver, (tab, None));
            begun.map_err(|why| crate::refused(&why)).ok()
        });
        if let Some(page) = begun {
            self.pages.get_mut(&page).expect("it began").is_service = true;
            self.services.pages.insert(at.clone(), page);
        }
        begun.is_some()
    }

    /// The document of this window, or the one that it is of: what a renderer says of a window that it does not have is of its first.
    pub fn document_at(&self, page: PageId, window: Navigable) -> Document {
        let root = self.root_at(page, window);
        let of = self.pages.get(&page);
        let inner = || of.and_then(|of| of.stands.document_of(window));
        root.or_else(inner).unwrap_or(DOCUMENT)
    }

    /// The window of this document, by its number in the renderer that has it.
    pub fn window_at(&self, (page, document): Root) -> Option<Navigable> {
        let page = self.pages.get(&page)?;
        let root = page.roots.get(&document).map(|of| of.window);
        root.or_else(|| page.stands.window_of(document))
    }

    /// The same by the number that no other window has.
    pub fn window_of(&self, root: Root) -> Option<WindowId> {
        self.windows.at(root.0, self.window_at(root)?)
    }

    pub fn has_window(&self, window: WindowId) -> bool {
        self.windows.is_there(window)
    }

    /// The document that this window shows, once a server or a worker brought it.
    pub fn shown_in(&self, window: WindowId) -> Option<Root> {
        let (page, number) = self.windows.shown(window)?;
        let root = self.root_at(page, number);
        let inner = || self.pages.get(&page)?.stands.shown_in(number);
        Some((page, root.or_else(inner)?))
    }

    /// The document that the frame shows for which this asks.
    pub fn replaces(&self, owed: &Owed) -> Option<Root> {
        let frame = owed.asked.frame.as_ref()?;
        let window = self.windows.at(owed.who.page, frame.window)?;
        self.shown_in(window)
    }

    /// Whether the address differs from that of the document in its fragment alone.
    pub fn is_near(&self, root: Root, address: &str) -> bool {
        let own = self.address(root);
        own.is_some_and(|own| is_fragment(own, address))
    }

    /// The record of a document whose visit is there, and the site of its tab.
    pub fn record_at(&self, (page, document): Root) -> Option<(&DocumentRecord, &Site)> {
        let page = self.pages.get(&page)?;
        let record = page.visit.as_ref()?.record(document, &page.document);
        Some((record, page.site(document)))
    }

    /// The dedicated worker that has this document ended.
    pub fn worker_ends(&mut self, root: Root) {
        let is_workers = self.record_at(root).is_some_and(|(of, _)| of.is_worker);
        if let Some(page) = self.pages.get_mut(&root.0).filter(|_| is_workers) {
            page.stands.ends(root.1);
        }
    }

    /// These documents are told that this registration serves them.
    pub fn are_claimed(&mut self, by: &Registration, all: &[Root]) {
        for root in all {
            // No worker has a `navigator.serviceWorker`.
            let Some(to) = self.window_at(*root) else {
                continue;
            };
            let Some(page) = self.pages.get(&root.0) else {
                continue;
            };
            let change = Change::Claims {
                registration: by.clone(),
                to,
            };
            let stores = Stores::Workers { change };
            self.tells_stores(vec![((root.0, page.outer_of(root.1)), stores)]);
        }
    }

    /// What the visit of this page is told from now on comes behind that answer.
    pub fn is_told_behind(&mut self, page: PageId, answer: u32) {
        let change = Change::Answered { answer };
        let stores = Stores::Workers { change };
        self.does(page, |renderer, at| renderer.stores(DOCUMENT, at, &stores));
    }

    /// The kind of client that a document is: that of a SharedWorker's page is the first worker in it.
    fn kind_of(&self, (page, document): Root) -> Option<Kind> {
        let of = self.pages.get(&page)?;
        let visit = of.visit.as_ref()?;
        if !visit.record(document, &of.document).is_worker {
            return Some(Kind::Window);
        }
        let first = visit.frames.keys().min();
        let is_shared = self.is_workers(page) && first == Some(&document);
        Some(if is_shared {
            Kind::SharedWorker
        } else {
            Kind::Worker
        })
    }

    /// See `Windows::looked`, of the window that this document is in.
    pub fn looked(&self, root: Root) -> u64 {
        let window = self.window_of(root);
        window.map_or(0, |window| self.windows.looked(window))
    }

    /// The document as a client of a service worker, which knows it by this name.
    pub fn as_client(&self, root: Root, id: &str) -> Option<Client> {
        let (record, _) = self.record_at(root)?;
        let kind = self.kind_of(root)?;
        let of = Client {
            id: Str::cut(id),
            address: Str::new(record.place.created())?,
            kind,
            is_nested: false,
            is_hidden: true,
            is_focused: false,
        };
        if kind != Kind::Window {
            return Some(of);
        }
        let window = self.window_of(root)?;
        let shown = self.shown_with(root.0, root.1)?;
        let is_hidden = shown.sizes.is_hidden;
        Some(Client {
            is_nested: !self.windows.is_tab(window),
            is_hidden,
            is_focused: !is_hidden && self.windows.has_focus(window),
            ..of
        })
    }

    /// Those pages but for this one that have a document of which that is so, each with the window of the first: its partition has all of its page's.
    pub fn partitions(
        &self,
        by: PageId,
        is_its: impl Fn(&DocumentRecord, &Site) -> bool,
    ) -> Vec<(PageId, Navigable)> {
        let others = self.pages.iter().filter(|(id, _)| **id != by);
        let others = others.filter_map(|(id, page)| {
            let visit = page.visit.as_ref().filter(|of| of.state != State::Ends)?;
            let mut roots = page.roots.iter();
            let is_its = |(document, shown): &(&Document, &Shown)| {
                is_its(visit.record(**document, &page.document), &shown.site)
            };
            roots.find(is_its).map(|(_, shown)| (*id, shown.window))
        });
        others.collect()
    }

    /// Brings a message of this page to these, each as from there, or to nobody.
    pub fn brings_letter(&mut self, by: PageId, post: Post, to: Vec<(PageId, From)>) {
        let hears = match &to[..] {
            [(hears, _)] if !matches!(post.to, To::Channel { .. }) => Some(*hears),
            _ => None,
        };
        let is_acted = self.is_acted(by);
        let letter = self.windows.letter(by, post, (hears, is_acted));
        self.windows.delivers(letter, to);
    }

    /// The same to the document of a client.
    pub fn brings_client(&mut self, by: PageId, post: Post, (to, worker): (Option<Root>, Worker)) {
        let to = to.and_then(|root| Some((root.0, self.window_at(root)?)));
        let to = to.map(|(page, to)| (page, From::Worker { to, worker }));
        self.brings_letter(by, post, to.into_iter().collect());
    }

    pub fn page_of_service(&self, at: &At) -> Option<PageId> {
        self.services.pages.get(at).copied()
    }

    /// `navigation`: the one that the event is for.
    pub fn tells_service(&mut self, at: &At, event: Event, navigation: Option<Navigation>) {
        if let Some(page) = self.services.pages.get(at).copied() {
            if let Event::Fetches { number, asked, .. } = &event
                && let Some(of) = self.pages.get_mut(&page)
            {
                let headers = asked
                    .headers
                    .iter()
                    .filter(|of| BROWSERS.contains(&&of.name[..]));
                let headers = headers.map(|of| (of.name.to_string(), of.value.to_vec()));
                let told = Told {
                    referrer: asked.referrer.to_string(),
                    headers: headers.collect(),
                    navigation,
                };
                of.events.insert(*number, told);
            }
            let stores = Stores::Event { event };
            let weight = match &stores {
                Stores::Event {
                    event: Event::Fetches { asked, .. },
                } => {
                    let headers = asked.headers.iter().map(|of| of.value.len());
                    let body = asked.body.as_ref().map_or(0, |of| of.len());
                    Post::weight(headers.sum::<usize>() + body, 0)
                }
                _ => Post::weight(0, 0),
            };
            if self.may_tell_solver(page, weight) {
                self.tells_solver(page, |renderer, at| renderer.stores(DOCUMENT, at, &stores));
            }
            self.does(page, |renderer, at| renderer.stores(DOCUMENT, at, &stores));
        }
    }

    /// This event of the worker is over.
    pub fn event_ends(&mut self, page: PageId, number: u32) {
        if let Some(of) = self.pages.get_mut(&page) {
            of.events.remove(&number);
        }
    }

    pub fn ends_service(&mut self, at: &At) {
        let Some(page) = self.services.pages.remove(at) else {
            return;
        };
        let tab = self.tab_of((page, DOCUMENT));
        // One that ended by itself may be gone with all that was of it.
        if self.pages.contains_key(&page) {
            self.ends(page);
        }
        if let Some(tab) = tab {
            self.windows.closes(tab);
        }
    }

    /// Those whose renderer ended by itself.
    pub fn lost_services(&self) -> Vec<At> {
        self.services_of(|page| !self.is_live(page))
    }

    /// Those that run in such a page.
    pub fn services_of(&self, is_such: impl Fn(PageId) -> bool) -> Vec<At> {
        let all = self.services.pages.iter();
        let such = all.filter(|(_, page)| is_such(**page));
        such.map(|(at, _)| at.clone()).collect()
    }

    /// The documents of all visits that a worker may serve, and the other workers that the zone has a record of.
    pub fn documents(&self) -> impl Iterator<Item = (Root, &DocumentRecord, &Site)> {
        let pages = self.pages.iter();
        let pages = pages.filter(|(_, page)| !page.is_own && !page.is_service);
        pages.flat_map(move |(id, page)| {
            // That of a SharedWorker's page no script sees.
            let is_seen = !self.is_workers(*id);
            let visit = page.visit.iter().filter(|of| of.state != State::Ends);
            visit.flat_map(move |visit| {
                let own = page.roots.keys();
                let own = own.filter(move |of| **of == DOCUMENT && is_seen);
                let all = own.chain(visit.frames.keys());
                all.map(move |document| {
                    let record = visit.record(*document, &page.document);
                    ((*id, *document), record, page.site(*document))
                })
            })
        })
    }

    /// Whether the document that this fetch brought waits for the frame that is to show it.
    pub fn is_coming(&self, fetch: FetchId) -> bool {
        let far = self.pages.values().flat_map(|page| page.far.values());
        let mut documents = far.filter_map(|of| match of {
            Far::Comes(framed) => framed.document.fetch,
            _ => None,
        });
        documents.any(|of| of == fetch)
    }

    /// What the zone has of the reply to this request of the worker's.
    pub fn reply_of(&self, at: &At, request: Request) -> Named {
        let page = self
            .services
            .pages
            .get(at)
            .and_then(|of| self.pages.get(of));
        let Some((page, had)) = page.and_then(|page| Some((page, page.heads.get(&request.0)?)))
        else {
            return Named::Nothing;
        };
        let (head, brought) = (&had.head, had.brought);
        if head.kind != OfReply::Opaque {
            return Named::Is(head.clone(), None, brought);
        }
        match page.opaque_bodies.of(request.0) {
            Opaque::Is(body) => Named::Is(head.clone(), Some(body.to_vec()), brought),
            Opaque::Comes => Named::Comes,
            Opaque::Nothing => Named::Nothing,
        }
    }

    /// This came of what a document did to the service workers of its key.
    pub fn workers_did(&mut self, owed: Owed, done: &Done) {
        let Some(page) = self.pages.get_mut(&owed.who.page) else {
            return;
        };
        let answer = Answer::of_kept(done.bytes());
        let took = took(owed.since);
        if let Some(place) = owed.place {
            page.replay.answered(place, answer.clone(), took, None);
        }
        page.answers(owed.who.is_visits, &owed.asked, answer, took);
    }

    /// Begins the fetch of a script that a new worker imports.
    pub fn imports(
        &mut self,
        owed: Owed,
        is_fresh: bool,
        zone: &mut Zone<'_>,
    ) -> Option<(FetchId, Owed)> {
        let page = self.pages.get_mut(&owed.who.page)?;
        let Owed {
            who,
            mut asked,
            place,
            ..
        } = owed;
        if is_fresh {
            asked.cache = apiclient_messages::Cache::NoCache;
        }
        // As for the script itself: see `session::workers::request`.
        if asked.destination == Destination::ServiceWorker {
            asked.credentials = Credentials::Omit;
        }
        let began = page.asks_server((who, None), asked, place, zone);
        began.expect("a request that was looked at as it came")
    }
}
