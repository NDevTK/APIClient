//! Messages between renderers that go neither to a window nor to a port: Service Workers §3.1.5 and §4.2.6 postMessage(), of a document or a worker to a
//! worker and back, and HTML §9.5 Broadcasting to other browsing contexts. Who hears one is found by the storage key of who posts it, which the zone has
//! of its own record.

use apiclient_messages::windows::{From, Navigable, Post, Proposed, To};

use super::Session;
use crate::isolation::Wall;
use crate::service_workers::{At, Client};
use crate::solving::{PageId, Root};

impl Session {
    /// A page posts a message.
    pub(super) fn posts(&mut self, page: PageId, post: Post) {
        match &post.to {
            To::Window { .. } | To::Port { .. } => {
                let wall = Wall {
                    popups: self.popups(),
                    isolation: &self.zone.isolation,
                };
                self.solving.posts(page, post, &wall);
            }
            To::Worker { from, worker } => {
                let to = self.worker_hears((page, *from), *worker);
                self.solving
                    .brings_letter(page, post, to.into_iter().collect());
            }
            To::Client { client } => {
                let own = self.solving.service_at(page).cloned();
                let worker = own.and_then(|at| {
                    let root = self.client_named(&at, client);
                    Some((root, self.serving.all.told(&at)?))
                });
                match worker {
                    Some(to) => self.solving.brings_client(page, post, to),
                    None => self.solving.brings_letter(page, post, Vec::new()),
                }
            }
            To::Channel { from, name } => {
                let root = (page, self.solving.document_at(page, *from));
                let key = self.key_at(root);
                let hears = key.map(|key| {
                    self.solving.partitions(page, |document, site| {
                        Session::storage_key(document, site).as_deref() == Some(&key)
                    })
                });
                let hears = hears.into_iter().flatten().map(|(page, to)| {
                    let name = name.clone();
                    (page, From::Channel { to, name })
                });
                let hears = hears.collect();
                self.solving.brings_letter(page, post, hears);
            }
        }
    }

    /// A path of a page's solver posts one.
    pub(super) fn proposes(&mut self, page: PageId, of: Proposed) {
        let wall = Wall {
            popups: self.popups(),
            isolation: &self.zone.isolation,
        };
        self.solving.proposes(page, of, &wall);
    }

    pub(super) fn key_at(&self, root: Root) -> Option<String> {
        let (document, site) = self.solving.record_at(root)?;
        Session::storage_key(document, site)
    }

    /// The renderer of the worker of this number, which begins if it was not there, and as what the message comes to it.
    fn worker_hears(
        &mut self,
        (page, from): (PageId, Navigable),
        worker: u32,
    ) -> Option<(PageId, From)> {
        let own = self.solving.service_at(page).cloned();
        let root = (page, self.solving.document_at(page, from));
        let key = match &own {
            Some(own) => own.key.clone(),
            None => self.key_at(root)?,
        };
        let at = At { key, worker };
        let from = match &own {
            Some(own) => Err(self.serving.all.told(own)?),
            None => {
                let id = self.serving.id_of(Client::Is(root));
                Ok(self.solving.as_client(root, &id)?)
            }
        };
        let number = self.serving.all.hears(&at, own.as_ref());
        let number = number?;
        self.acts_of_workers();
        let from = match from {
            Ok(client) => From::Client { number, client },
            Err(worker) => From::Fellow { number, worker },
        };
        Some((self.solving.page_of_service(&at)?, from))
    }
}
