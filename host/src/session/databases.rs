//! The databases of the pages: what they ask goes to `databases`, which says who has its turn, and to the disk.

use apiclient_messages::List;
use apiclient_messages::databases::{Does, Done, Units};
use apiclient_messages::own::Weighs;
use apiclient_messages::visit::Stores;

use super::Session;
use crate::databases::{Act, Came, Commits, Databases};
use crate::site_store::Answer;
use crate::solving::{Owed, PageId};

/// What the disk was asked for.
pub(super) enum OnDisk {
    Lists(Owed),
    /// What the database of this storage key has, by whom it is owed, and the number of the turn, which is 0 for a path that no other page hears of.
    Reads(String, Units, u32, Owed),
    Keeps(String, Commits<PageId, Owed>),
    /// What all that the key has weighs.
    Weighs(Owed),
}

/// Those of each storage key that a page has something to do with.
pub(super) type All = std::collections::HashMap<String, Databases<PageId, Owed>>;

impl Session {
    pub(super) fn asks_weight(&mut self, owed: Owed, key: Option<String>) {
        let Some(key) = key else {
            return self.solving.weighed(owed, &Weighs::NOTHING);
        };
        let number = self.sites.weighs(key);
        self.on_disk.insert(number, OnDisk::Weighs(owed));
    }

    pub(super) fn asks_database(&mut self, owed: Owed, key: Option<String>, does: Does) {
        let Some(key) = key else {
            return self.solving.databases_did(owed, &Done::Apart);
        };
        if does == Does::Lists {
            let number = self.sites.lists_databases(key);
            self.on_disk.insert(number, OnDisk::Lists(owed));
            return;
        }
        if owed.is_of_visit() {
            let page = owed.page();
            let all = self.databases.entry(key.clone()).or_default();
            let acts = all.does(page, does, owed);
            return self.does_databases(&key, acts);
        }
        // What a solver's path does is in its own world alone, which begins with what is there.
        match does {
            Does::Comes { name, reads: true } => self.reads_database(key, name, 0, owed),
            _ => self.solving.databases_did(owed, &Done::Apart),
        }
    }

    fn reads_database(&mut self, key: String, name: Units, turn: u32, owed: Owed) {
        let number = self.sites.finds_database(key.clone(), name.clone());
        let asked = OnDisk::Reads(key, name, turn, owed);
        self.on_disk.insert(number, asked);
    }

    fn does_databases(&mut self, key: &str, acts: Vec<Act<PageId, Owed>>) {
        for act in acts {
            match act {
                Act::Answers(owed, done) => self.solving.databases_did(owed, &done),
                Act::Tells(page, change) => {
                    let stores = Stores::Databases { change };
                    self.solving.tells_page(page, stores, |document, site| {
                        Session::storage_key(document, site).as_deref() == Some(key)
                    });
                }
                Act::Reads(owed, name, turn) => {
                    self.reads_database(key.to_owned(), name, turn, owed);
                }
                Act::Keeps(of) => {
                    let (name, commit) = (of.name.clone(), of.commit.clone());
                    let number = self.sites.keeps_database(key.to_owned(), name, commit);
                    self.on_disk
                        .insert(number, OnDisk::Keeps(key.to_owned(), of));
                }
            }
        }
        if self.databases.get(key).is_some_and(Databases::is_empty) {
            self.databases.remove(key);
        }
    }

    /// The disk says this of a database.
    pub(super) fn disk_said(&mut self, number: u64, answer: Answer) {
        let asked = self.on_disk.remove(&number).expect("it was asked for once");
        match (asked, answer) {
            (OnDisk::Lists(owed), Answer::Databases(_, all)) => {
                let done = List::new(all).map_or(Done::Apart, |all| Done::Lists { all });
                self.solving.databases_did(owed, &done);
            }
            (OnDisk::Weighs(owed), Answer::Weighs(_, of)) => self.solving.weighed(owed, &of),
            (OnDisk::Reads(_, _, 0, owed), Answer::Database(_, found)) => {
                let done = Done::Turn { turn: 0, found };
                self.solving.databases_did(owed, &done);
            }
            (OnDisk::Reads(key, name, turn, owed), Answer::Database(_, found)) => {
                let page = owed.page();
                let acts = match self.databases.get_mut(&key) {
                    Some(all) => all.was_read((page, owed), (&name, turn), found),
                    None => vec![Act::Answers(owed, Done::Apart)],
                };
                self.does_databases(&key, acts);
            }
            (OnDisk::Keeps(key, of), Answer::Committed(_, came)) => {
                let acts = match self.databases.get_mut(&key) {
                    Some(all) => all.was_kept(of, came),
                    None => vec![Act::Answers(of.owed, done_of(came))],
                };
                self.does_databases(&key, acts);
            }
            _ => unreachable!("the disk answers what it was asked"),
        }
    }

    /// Those that waited for a page that the person left, or whose renderer is gone, go on.
    pub(super) fn databases_leave(&mut self) {
        for key in self.databases.keys().cloned().collect::<Vec<_>>() {
            let pages = self.databases[&key].pages();
            let gone = pages
                .into_iter()
                .filter(|page| !self.solving.is_live(*page));
            for page in Vec::from_iter(gone) {
                if let Some(all) = self.databases.get_mut(&key) {
                    let acts = all.leaves(page);
                    self.does_databases(&key, acts);
                }
            }
        }
    }

    /// The databases of the storage keys of which this is true are gone.
    pub(super) fn databases_end(&mut self, is_its: &dyn Fn(&str) -> bool) {
        let keys = self.databases.keys().filter(|key| is_its(key));
        for key in keys.cloned().collect::<Vec<_>>() {
            let acts = self.databases.get_mut(&key).expect("just seen").ends();
            self.does_databases(&key, acts);
        }
    }
}

fn done_of(came: Came) -> Done {
    match came {
        Came::IsKept => Done::Did,
        Came::TooMuch => Done::TooMuch,
        Came::Apart => Done::Apart,
    }
}
