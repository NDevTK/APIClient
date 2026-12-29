//! Service Workers §4.2 Client and §4.3 Clients: which documents a worker is told of, and WindowClient.navigate(). Those are of its own storage key, by the
//! zone's records, and it may have one go that it serves.
//!
//! Residual. Not covered: as clients, a document of an `srcdoc` and a worker of a `blob:` address, of which the zone has no record. The next diff builds:
//! that record, by what the renderer says of them. Absence shows as: `clients.matchAll()` that finds none of these, where Chrome's has each.

use apiclient_messages::service_workers::{Client as Told, Does, Done, Error, Kind};
use apiclient_messages::visit::{Disposition, Target};
use apiclient_messages::{List, Str};
use url::Url;

use super::Session;
use super::workers::record_of;
use crate::service_workers::{At, Client};
use crate::solving::{Owed, PageId, Root, WindowId};

/// A navigate() whose document did not come yet.
///
/// Residual. Not covered: one that brings none, as an answer of 204 or a file. The next diff builds: the end of a navigation as the tab hears it. Absence
/// shows as: a promise of a worker that is settled by neither, for as long as its event lasts.
pub struct Goes {
    owed: Owed,
    at: At,
    window: WindowId,
    was: Root,
    address: String,
}

impl Session {
    /// The document of the worker's storage key that has this name.
    pub(super) fn client_named(&self, at: &At, id: &str) -> Option<Root> {
        let mut all = self.serving.ids.iter();
        let (client, _) = all.find(|(_, own)| &own[..] == id)?;
        let Client::Is(root) = client else {
            return None;
        };
        let is_its = self.key_at(*root).as_ref() == Some(&at.key);
        is_its.then_some(*root)
    }

    /// Service Workers §4.3.1 get() and §4.3.2 matchAll() of the worker that this page is there for: first the windows, the
    /// one that had the focus last before the others, and else in the order that they came, as in Chrome 159.
    pub(super) fn clients_of(&mut self, page: PageId, does: &Does) -> Done {
        let Some(at) = self.solving.service_at(page).cloned() else {
            return Done::Apart;
        };
        let mut all: Vec<Told> = match does {
            Does::Names { client } => {
                let root = self.client_named(&at, client);
                let told = root.and_then(|root| self.solving.as_client(root, client));
                told.into_iter().collect()
            }
            Does::Matches { kind, is_of_all } => {
                let documents = self.solving.documents();
                let documents = documents.filter(|(_, document, site)| {
                    let key = Session::storage_key(document, site);
                    document.is_secure && key.as_deref() == Some(&at.key)
                });
                let mut roots: Vec<Root> = documents.map(|(root, ..)| root).collect();
                let mut told = Vec::new();
                roots.sort_by_key(|root| std::cmp::Reverse(self.solving.looked(*root)));
                for root in roots {
                    if *is_of_all || self.serving.all.is_served_by(root, &at) {
                        let id = self.serving.id_of(Client::Is(root));
                        told.extend(self.solving.as_client(root, &id));
                    }
                }
                told.retain(|of| kind.is_none_or(|kind| of.kind == kind));
                told
            }
            _ => return Done::Apart,
        };
        all.sort_by_key(|of| of.kind != Kind::Window);
        List::new(all).map_or(Done::Apart, |clients| Done::Are { clients })
    }

    /// §4.2.11 navigate(): the document of this name goes there, as if its own script had it do so, but by the worker's word.
    pub(super) fn navigates(&mut self, owed: Owed, client: &str, address: &str) {
        let Some(at) = self.solving.service_at(owed.page()).cloned() else {
            return self.solving.workers_did(owed, &Done::Apart);
        };
        let fails = |why: &str| Done::Fails {
            error: Error::Type,
            why: Str::cut(why),
        };
        let root = self.client_named(&at, client);
        let there = root.and_then(|root| Some((root, self.solving.window_of(root)?)));
        let Some((root, window)) = there else {
            return self
                .solving
                .workers_did(owed, &fails("The client was not found."));
        };
        if !self.serving.all.is_served_by(root, &at) {
            let why = "This service worker is not the client's active service worker.";
            return self.solving.workers_did(owed, &fails(why));
        }
        let worker = self.serving.all.told(&at);
        let record = worker.and_then(|worker| record_of(&self.zone, &at.key, &worker.address));
        let url = Url::parse(address, None).filter(|of| matches!(of.scheme(), "http" | "https"));
        let to = url.and_then(|url| {
            Some(Target {
                method: Str::new("GET")?,
                address: Str::new(url.as_str())?,
                headers: List::new(Vec::new())?,
                body: None,
                replaces: false,
                window: Str::new("")?,
                stands: Disposition::Front,
                popup: None,
                policy: Str::new("")?,
                download: None,
                is_of_link: false,
                is_of_form: false,
                other: Some(self.solving.window_at(root)?),
            })
        });
        let (Some((record, _)), Some(to)) = (record, to) else {
            let why = format!("Cannot navigate to URL: {address}");
            return self.solving.workers_did(owed, &fails(&why));
        };
        let is_near = self.solving.is_near(root, &to.address);
        self.leaves(root, to, record, false);
        let goes = Goes {
            owed,
            at,
            window,
            was: root,
            address: address.to_owned(),
        };
        match is_near {
            true => self.has_gone(goes, Some(root)),
            false => self.serving.goes.push(goes),
        }
    }

    /// Answers those whose documents are there.
    pub(super) fn clients_go_on(&mut self) {
        for goes in std::mem::take(&mut self.serving.goes) {
            let is_there = self.solving.has_window(goes.window);
            let shown = self.solving.shown_in(goes.window);
            match shown.filter(|shown| *shown != goes.was) {
                None if is_there => self.serving.goes.push(goes),
                shown => self.has_gone(goes, shown),
            }
        }
    }

    /// The window shows this now, or is there no more.
    fn has_gone(&mut self, goes: Goes, shown: Option<Root>) {
        let Goes {
            owed, at, address, ..
        } = goes;
        let done = match shown {
            None => Done::Fails {
                error: Error::Type,
                why: Str::cut(&format!("Cannot navigate to URL: {address}")),
            },
            Some(root) => {
                let is_its = self.key_at(root).as_ref() == Some(&at.key);
                let told = is_its.then(|| {
                    let id = self.serving.id_of(Client::Is(root));
                    self.solving.as_client(root, &id)
                });
                let clients = List::new(told.flatten().into_iter().collect());
                clients.map_or(Done::Apart, |clients| Done::Are { clients })
            }
        };
        self.solving.workers_did(owed, &done);
    }
}
