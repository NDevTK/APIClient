//! What sites keep in the profile, by the storage key of their documents: Storage Standard §4.5 "storage shelf", of which the caches of Service
//! Workers §5.5 are there. A page asks for it by a request that never leaves (`Destination::Kept`), and `disk` has the files, on a thread of its own:
//! no page waits for another's, and the session for none.
//!
//! Residual. Not covered: `localStorage` and databases. The next diff builds: `localStorage`, beside the caches of its key. Absence shows as: a page that
//! finds nothing of what it stored before the browser was closed.

mod disk;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;

use apiclient_messages::caches::{Does, Done, Head};
use apiclient_sandbox::pump::Waker;

use disk::Disk;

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
    /// To `asks_reply`: all of the reply that the entry has, for whom no page hears of it.
    Reply(u64, Option<(Head, Vec<u8>)>),
    /// To `asks_workers` of this key: what `service_workers::kept` made of its registrations, or none where it has none.
    Workers(String, Option<Vec<u8>>),
}

enum Ask {
    Does(u64, Asks),
    Reply(u64, String, u32),
    Workers(String),
    /// The registrations of the key are these from now on.
    KeepsWorkers(String, Option<Vec<u8>>),
    /// The person takes away all that the sites keep.
    Clears,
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
    pub fn start(at: PathBuf, session: Waker) -> SiteStore {
        let (asks, asked) = channel();
        let (answered, answers) = channel();
        let run = move || {
            let mut disk = Disk::at(at);
            let answers = |answer| {
                // The session may have ended.
                let _ = answered.send(answer);
                session.wake();
            };
            while let Some(ask) = next(&asked, &mut disk) {
                match ask {
                    Ask::Clears => disk.clears(),
                    Ask::KeepsWorkers(key, bytes) => disk.keeps_workers(&key, bytes.as_deref()),
                    Ask::Does(number, asks) => answers(Answer::Kept(number, disk.does(asks))),
                    Ask::Reply(number, key, entry) => {
                        answers(Answer::Reply(number, disk.reply(&key, entry)));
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

    pub fn asks_workers(&self, key: String) {
        self.says(Ask::Workers(key));
    }

    pub fn keeps_workers(&self, key: String, bytes: Option<Vec<u8>>) {
        self.says(Ask::KeepsWorkers(key, bytes));
    }

    pub fn clears(&self) {
        self.says(Ask::Clears);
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
