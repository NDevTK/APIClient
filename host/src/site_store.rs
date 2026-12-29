//! What sites keep in the profile, by the storage key of their documents: Storage Standard §4.5 "storage shelf", of which the caches of Service
//! Workers §5.5 and the databases are there. A page asks for it by a request that never leaves (`own::Own`), and `disk` has the files, on a thread of its own:
//! no page waits for another's, and the session for none.

mod databases;
mod disk;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;

use apiclient_messages::caches::{Does, Done, Head};
use apiclient_messages::databases::{Commit, Listed as InDatabases, Units};
use apiclient_messages::own::Weighs;
use apiclient_messages::service_workers::Asked;
use apiclient_sandbox::os_crypt::StoreKey;
use apiclient_sandbox::pump::Waker;
use apiclient_seal::Lock;

use crate::databases::Came;
use disk::Disk;

/// The name of this store among those of the profile, by which its key is drawn.
pub const STORE: &str = "site storage";

/// What a document asks for.
pub struct Asks {
    pub key: String,
    pub does: Does,
    /// Whether the person's visit does it. What a solver's path does changes nothing.
    pub is_visits: bool,
}

/// What came of it.
pub enum Kept {
    Done(Done),
    /// Of `Does::Reads`: the bytes of the entry, or none where it is gone.
    Body(Option<Vec<u8>>),
}

pub enum Answer {
    /// To `asks`, of this number.
    Kept(u64, Kept),
    /// To `asks_reply` and `finds`: all of the reply that the entry has, for whom no page hears of it.
    Reply(u64, Option<(Head, Vec<u8>)>),
    /// To `lists_databases`.
    Databases(u64, Vec<InDatabases>),
    /// To `finds_database`: none where nothing is kept.
    Database(u64, Option<Commit>),
    /// To `keeps_database`.
    Committed(u64, Came),
    /// To `weighs`.
    Weighs(u64, Weighs),
    /// To `asks_workers` of this key: what `service_workers::kept` made of its registrations, or none where it has none.
    Workers(String, Option<Vec<u8>>),
}

enum Ask {
    Does(u64, Asks),
    Reply(u64, String, u32),
    Finds(u64, String, Option<String>, Box<Asked>),
    Workers(String),
    Databases(u64, String),
    Database(u64, String, Units),
    KeepsDatabase(u64, String, Units, Commit),
    Weighs(u64, String),
    /// The registrations of the key are these from now on.
    KeepsWorkers(String, Option<Vec<u8>>),
    /// The person takes away all that the keys have of which this is true.
    Removes(Box<dyn Fn(&str) -> bool + Send>),
    Lists(Sender<Lists>),
    /// See `Disk::locks`.
    Locks(String, Lock),
    /// All goes, also what did not open, and what comes is by this key, or is not kept.
    Begins(Option<StoreKey>),
}

/// What a storage key keeps: the key, how many bytes its files have, and when it was used last, in seconds since 1970.
pub type Listed = (String, u64, u64);

pub struct Lists {
    pub all: Vec<Listed>,
    /// There are files that do not open, of which nothing is known.
    pub has_unopened: bool,
}

pub struct SiteStore {
    /// None once the session is over.
    asks: Option<Sender<Ask>>,
    answers: Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
    last: u64,
}

impl SiteStore {
    /// That of the directory `at`, which need not exist yet. It wakes `session` with each answer.
    /// Without a key nothing is read of what stands there, and nothing is kept.
    pub fn start(at: PathBuf, key: Option<StoreKey>, session: Waker) -> SiteStore {
        let (asks, asked) = channel();
        let (answered, answers) = channel();
        let run = move || {
            let mut disk = Disk::at(at, key);
            let answers = |answer| {
                // The session may have ended.
                let _ = answered.send(answer);
                session.wake();
            };
            while let Some(ask) = next(&asked, &mut disk) {
                match ask {
                    Ask::Removes(is_its) => disk.removes(is_its),
                    Ask::Locks(site, lock) => disk.locks(&site, lock),
                    Ask::Begins(key) => disk.begins_anew(key),
                    Ask::Lists(to) => {
                        // Nobody may look at it any more.
                        let _ = to.send(Lists {
                            all: disk.lists(),
                            has_unopened: disk.has_unopened(),
                        });
                        session.wake();
                    }
                    Ask::KeepsWorkers(key, bytes) => disk.keeps_workers(&key, bytes.as_deref()),
                    Ask::Does(number, asks) => answers(Answer::Kept(number, disk.does(asks))),
                    Ask::Reply(number, key, entry) => {
                        answers(Answer::Reply(number, disk.reply(&key, entry)));
                    }
                    Ask::Finds(number, key, name, asked) => {
                        let entry = disk.found(&key, name.as_deref(), &asked);
                        let reply = entry.and_then(|entry| disk.reply(&key, entry));
                        answers(Answer::Reply(number, reply));
                    }
                    Ask::Weighs(number, key) => {
                        answers(Answer::Weighs(number, disk.weighs(&key)));
                    }
                    Ask::Databases(number, key) => {
                        answers(Answer::Databases(number, disk.lists_databases(&key)));
                    }
                    Ask::Database(number, key, name) => {
                        answers(Answer::Database(number, disk.finds_database(&key, &name)));
                    }
                    Ask::KeepsDatabase(number, key, name, commit) => {
                        let came = disk.keeps_database(&key, &name, &commit);
                        answers(Answer::Committed(number, came));
                    }
                    Ask::Workers(key) => {
                        let bytes = disk.workers(&key);
                        answers(Answer::Workers(key, bytes));
                    }
                }
            }
        };
        let thread = std::thread::Builder::new().name("site storage".to_owned());
        let thread = thread.spawn(run).expect("the OS refused a thread");
        SiteStore {
            asks: Some(asks),
            answers,
            thread: Some(thread),
            last: 0,
        }
    }

    /// Asks for this behind all that was asked before. The number that its answer has.
    pub fn asks(&mut self, asks: Asks) -> u64 {
        self.last += 1;
        self.says(Ask::Does(self.last, asks));
        self.last
    }

    /// The reply of this entry whole. The number that it has.
    pub fn asks_reply(&mut self, key: String, entry: u32) -> u64 {
        self.last += 1;
        self.says(Ask::Reply(self.last, key, entry));
        self.last
    }

    /// The reply to this request that the cache of this name has, or the first of all that has one. The number that it has.
    pub fn finds(&mut self, key: String, name: Option<String>, asked: Asked) -> u64 {
        self.last += 1;
        self.says(Ask::Finds(self.last, key, name, Box::new(asked)));
        self.last
    }

    /// How much a key keeps. It has a number, as `asks` has.
    pub fn weighs(&mut self, key: String) -> u64 {
        self.last += 1;
        self.says(Ask::Weighs(self.last, key));
        self.last
    }

    /// The names of the databases of a key. Each of these three has a number, as `asks` has.
    pub fn lists_databases(&mut self, key: String) -> u64 {
        self.last += 1;
        self.says(Ask::Databases(self.last, key));
        self.last
    }

    pub fn finds_database(&mut self, key: String, name: Units) -> u64 {
        self.last += 1;
        self.says(Ask::Database(self.last, key, name));
        self.last
    }

    pub fn keeps_database(&mut self, key: String, name: Units, commit: Commit) -> u64 {
        self.last += 1;
        self.says(Ask::KeepsDatabase(self.last, key, name, commit));
        self.last
    }

    pub fn asks_workers(&self, key: String) {
        self.says(Ask::Workers(key));
    }

    pub fn keeps_workers(&self, key: String, bytes: Option<Vec<u8>>) {
        self.says(Ask::KeepsWorkers(key, bytes));
    }

    /// All goes that the keys have of which this is true, once what was asked before is done.
    pub fn removes(&self, is_its: impl Fn(&str) -> bool + Send + 'static) {
        self.says(Ask::Removes(Box::new(is_its)));
    }

    /// The lock of a site stands so, once what was asked before is done.
    pub fn locks(&self, site: &str, lock: Lock) {
        self.says(Ask::Locks(site.to_owned(), lock));
    }

    /// All goes, also what did not open, once what was asked before is done.
    pub fn begins_anew(&self, key: Option<StoreKey>) {
        self.says(Ask::Begins(key));
    }

    /// What each key keeps behind all that was asked before, once that is known, by which the session wakes.
    pub fn lists(&self) -> Receiver<Lists> {
        let (to, listed) = channel();
        self.says(Ask::Lists(to));
        listed
    }

    fn says(&self, ask: Ask) {
        let asks = self.asks.as_ref().expect("the session goes on");
        asks.send(ask).expect("the thread ends behind the session");
    }

    pub fn answers(&self) -> impl Iterator<Item = Answer> + '_ {
        self.answers.try_iter()
    }
}

/// The next that is asked, or none once nobody asks any more. While nothing is, the disk has the list of the sites as it is.
fn next(asked: &Receiver<Ask>, disk: &mut Disk) -> Option<Ask> {
    match asked.try_recv() {
        Ok(ask) => Some(ask),
        Err(TryRecvError::Empty | TryRecvError::Disconnected) => {
            disk.settles();
            asked.recv().ok()
        }
    }
}

/// What was asked is on the disk before the session is over.
impl Drop for SiteStore {
    fn drop(&mut self) {
        self.asks = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
