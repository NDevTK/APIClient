//! What sites keep in the profile, by the storage key of their documents: Storage Standard §4.5 "storage shelf", of which the caches of Service
//! Workers §5.5 are there. A page asks for it by a request that never leaves (`Destination::Kept`), and `disk` has the files, on a thread of its own:
//! no page waits for another's, and the session for none.
//!
//! Residual. Not covered: databases and registrations. The next diff builds: the registrations of service workers, beside the caches of
//! their key. Absence shows as: a page that finds nothing of what it stored before the browser was closed.

mod disk;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread::JoinHandle;

use apiclient_messages::caches::{Does, Done};
use apiclient_sandbox::os_crypt::StoreKey;
use apiclient_sandbox::pump::Waker;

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

enum Ask {
    Does(u64, Asks),
    /// The person takes away all that the keys have of which this is true.
    Removes(Box<dyn Fn(&str) -> bool + Send>),
    Lists(Sender<Lists>),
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
    answers: Receiver<(u64, Kept)>,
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
            while let Some(ask) = next(&asked, &mut disk) {
                match ask {
                    Ask::Removes(is_its) => disk.removes(is_its),
                    Ask::Begins(key) => disk.begins_anew(key),
                    Ask::Lists(to) => {
                        // Nobody may look at it any more.
                        let _ = to.send(Lists {
                            all: disk.lists(),
                            has_unopened: disk.has_unopened(),
                        });
                        session.wake();
                    }
                    Ask::Does(number, asks) => {
                        // The session may have ended.
                        let _ = answered.send((number, disk.does(asks)));
                        session.wake();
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

    /// All goes that the keys have of which this is true, once what was asked before is done.
    pub fn removes(&self, is_its: impl Fn(&str) -> bool + Send + 'static) {
        self.says(Ask::Removes(Box::new(is_its)));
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

    pub fn answers(&self) -> impl Iterator<Item = (u64, Kept)> + '_ {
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
