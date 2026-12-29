//! The locks of the pages: what they ask goes to `locks`, which says which request has its own.

use apiclient_messages::Str;
use apiclient_messages::locks::{Does, Done};
use apiclient_messages::visit::Stores;

use super::Session;
use crate::locks::{Act, Locks};
use crate::solving::{self, Owed, PageId, Root};

#[derive(Default)]
pub(super) struct All {
    keys: std::collections::HashMap<String, Locks<PageId, Owed>>,
    /// What a snapshot calls each document that asked for something: 32 random digits, as in Chrome 159.
    clients: std::collections::BTreeMap<Root, Str<64>>,
}

impl Session {
    pub(super) fn asks_lock(&mut self, owed: Owed, key: Option<String>, does: Does) {
        // What a solver's path has is in its own world alone.
        let (Some(key), Some(root)) = (key, owed.visits()) else {
            return self.solving.locks_did(owed, &Done::Apart);
        };
        let client = self.locks.clients.entry(root).or_insert_with(|| {
            let [a, b] = [solving::random(), solving::random()];
            Str::cut(&format!("{a:016X}{b:016X}"))
        });
        let client = client.clone();
        let all = self.locks.keys.entry(key.clone()).or_default();
        let acts = all.does((root.0, client), does, owed);
        self.does_locks(&key, acts);
    }

    fn does_locks(&mut self, key: &str, acts: Vec<Act<PageId, Owed>>) {
        for act in acts {
            match act {
                Act::Answers(owed, done) => self.solving.locks_did(owed, &done),
                Act::Tells(page, change) => {
                    let stores = Stores::Locks { change };
                    self.solving.tells_page(page, stores, |document, site| {
                        Session::storage_key(document, site).as_deref() == Some(key)
                    });
                }
            }
        }
        if self.locks.keys.get(key).is_some_and(Locks::is_empty) {
            self.locks.keys.remove(key);
        }
    }

    /// Those that waited for a page that the person left, or whose renderer is gone, go on.
    pub(super) fn locks_leave(&mut self) {
        for key in self.locks.keys.keys().cloned().collect::<Vec<_>>() {
            for page in self.locks.keys[&key].pages() {
                if !self.solving.is_live(page)
                    && let Some(all) = self.locks.keys.get_mut(&key)
                {
                    let acts = all.leaves(page);
                    self.does_locks(&key, acts);
                }
            }
        }
        let solving = &self.solving;
        self.locks.clients.retain(|of, _| solving.is_there(*of));
    }
}
