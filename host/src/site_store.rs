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

enum Ask {
    Does(u64, Asks),
    /// The person takes away all that the site of this key keeps.
    Removes(String),
    Lists(Sender<Vec<Listed>>),
}

/// What a storage key keeps: the key, how many bytes its files have, and when it was used last, in seconds since 1970.
pub type Listed = (String, u64, u64);

pub struct SiteStore {
    /// None once the session is over.
    asks: Option<Sender<Ask>>,
    answers: Receiver<(u64, Kept)>,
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
            while let Some(ask) = next(&asked, &mut disk) {
                match ask {
                    Ask::Removes(key) => disk.removes(&key),
                    Ask::Lists(to) => {
                        // Nobody may look at it any more.
                        let _ = to.send(disk.lists());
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

    pub fn removes(&self, key: String) {
        self.says(Ask::Removes(key));
    }

    /// What each key keeps behind all that was asked before, once that is known, by which the session wakes.
    pub fn lists(&self) -> Receiver<Vec<Listed>> {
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
