//! One host per user data directory, as Chromium's process singleton keeps one browser per profile
//! (chrome/browser/process_singleton.h). The host that stands on a directory holds the OS's lock on its
//! `SingletonLock`, which the OS releases however that process ends, so no lock outlives its holder. Its
//! `SingletonSocket` names the holder's socket and process: a second start hands the holder its address over it and
//! ends. A holder that is only finishing says so there, and the second start takes the directory once it lets go,
//! which it does before the solver's frontiers are written down (Session::release_profile): those stand under a lock
//! of their own (StoreLock).

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use apiclient_sandbox::local_socket::{Listener, Stream, connect};
use apiclient_sandbox::pump::Waker;
use serde_json::{Value, json};

/// How long a second start waits for the holder's answer, and for a holder that has just taken the lock to name its
/// socket: process_singleton_posix.cc's kTimeoutInSeconds.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(20);
/// How often a start asks again for a directory its holder has not let go of.
pub const RETRY_EVERY: Duration = Duration::from_millis(50);
/// What `SingletonSocket` holds while its holder is finishing.
const FINISHING: &str = "finishing";
/// The longest start message the holder reads: past it, an address no person typed.
const MESSAGE_MAX: u64 = 2 << 20;

const OPENED: &str = "opened";
const WAIT: &str = "wait";
const REFUSED: &str = "refused ";

/// What a start asks for, which the holder does in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// Whether it would open a window.
    pub window: bool,
    /// The address it would open.
    pub seed: Option<String>,
}

impl Start {
    fn message(&self) -> String {
        format!("{}\n", json!({"window": self.window, "seed": self.seed}))
    }

    /// A message as `message` writes it, or None.
    fn parse(line: &str) -> Option<Start> {
        let v: Value = serde_json::from_str(line).ok()?;
        let seed = match v.get("seed")? {
            Value::Null => None,
            s => Some(s.as_str()?.to_owned()),
        };
        Some(Start {
            window: v.get("window")?.as_bool()?,
            seed,
        })
    }
}

/// What came of asking for a user data directory.
pub enum Asked {
    /// This process holds it.
    Held(ProcessSingleton),
    /// The holder did what the start asked.
    Handed,
    /// The holder is finishing: the directory is to be asked for again.
    Finishing,
    /// Another host holds it and does not take the start, with the reason.
    Refused(String),
}

/// The user data directory `dir` asked for by `start`, made if it does not exist.
pub fn ask(dir: &Path, start: &Start) -> Asked {
    std::fs::create_dir_all(dir).unwrap_or_else(|e| {
        panic!(
            "the user data directory {} cannot be made: {e}",
            dir.display()
        )
    });
    let lock = open_lock(&dir.join("SingletonLock"));
    let socket = dir.join("SingletonSocket");
    let until = Instant::now() + ANSWER_TIMEOUT;
    loop {
        if try_lock(&lock) {
            return Asked::Held(ProcessSingleton::new(lock, socket));
        }
        // A socket file that is missing or that nothing answers at is one a host that just took the lock is about
        // to write.
        let named = std::fs::read_to_string(&socket).unwrap_or_default();
        let mut lines = named.lines();
        let (address, holder) = (
            lines.next().unwrap_or(""),
            lines.next().unwrap_or("unknown"),
        );
        if address == FINISHING {
            return Asked::Finishing;
        }
        if let Ok(s) = connect(address) {
            match hand(s, start) {
                Answer::Opened => return Asked::Handed,
                Answer::Refused(why) => return Asked::Refused(why),
                Answer::Ended => {}
                Answer::Silent => {
                    return Asked::Refused(format!(
                        "the host with process id {holder} does not answer"
                    ));
                }
            }
        } else if Instant::now() >= until {
            return Asked::Refused(format!(
                "process {holder} holds it and answers at no socket"
            ));
        }
        std::thread::sleep(RETRY_EVERY);
    }
}

enum Answer {
    Opened,
    Refused(String),
    /// The holder closed the socket with no answer: it is finishing, or gone.
    Ended,
    Silent,
}

/// `start` handed to the holder at `s`, and its answer. A holder that says to wait has the start and does it once
/// its person decided what they are asked.
fn hand(mut s: Stream, start: &Start) -> Answer {
    let (tx, rx) = channel();
    let message = start.message();
    // The socket's reads block with no time limit, so a thread makes them, which ends with the socket or this process.
    std::thread::spawn(move || {
        if s.write_all(message.as_bytes()).is_err() {
            return;
        }
        for line in BufReader::new(s).lines() {
            let Ok(line) = line else { return };
            if tx.send(line).is_err() {
                return;
            }
        }
    });
    let mut said = rx.recv_timeout(ANSWER_TIMEOUT);
    while said.as_deref() == Ok(WAIT) {
        said = rx.recv().map_err(|_| RecvTimeoutError::Disconnected);
    }
    match said {
        Ok(l) if l == OPENED => Answer::Opened,
        Ok(l) => Answer::Refused(l.strip_prefix(REFUSED).unwrap_or(&l).to_owned()),
        Err(RecvTimeoutError::Disconnected) => Answer::Ended,
        Err(RecvTimeoutError::Timeout) => Answer::Silent,
    }
}

/// A second start waiting for this host's answer. Dropped unanswered, it takes the directory itself once this host
/// lets go of it.
pub struct SecondStart {
    pub start: Start,
    stream: Stream,
}

impl SecondStart {
    // A start whose process ended meanwhile reads no answer.
    fn say(&mut self, line: &str) {
        let _ = self.stream.write_all(format!("{line}\n").as_bytes());
    }

    /// It waits on something the person was asked, for as long as they take.
    pub fn wait(&mut self) {
        self.say(WAIT);
    }

    pub fn opened(mut self) {
        self.say(OPENED);
    }

    pub fn refused(mut self, why: &str) {
        self.say(&format!("{REFUSED}{}", why.replace(['\r', '\n'], " ")));
    }
}

/// This process's hold on a user data directory; dropped, another host may take it.
pub struct ProcessSingleton {
    /// Closed last, after the directory names no socket of this process.
    socket: PathBuf,
    listening: Option<Listening>,
    waker: Arc<Mutex<Option<Waker>>>,
    starts: Receiver<SecondStart>,
    _lock: File,
}

struct Listening {
    address: String,
    ended: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<()>,
}

impl ProcessSingleton {
    fn new(lock: File, socket: PathBuf) -> ProcessSingleton {
        let listener =
            Listener::bind().unwrap_or_else(|e| panic!("the host's socket cannot be bound: {e}"));
        let address = listener.address().to_owned();
        write_socket(&socket, &format!("{address}\n{}\n", std::process::id()));
        let (tx, starts) = channel();
        let waker = Arc::new(Mutex::new(None));
        let ended = Arc::new(AtomicBool::new(false));
        let thread = {
            let (ended, waker) = (ended.clone(), waker.clone());
            std::thread::Builder::new()
                .name("singleton".to_owned())
                .spawn(move || listen(&listener, &ended, &tx, &waker))
                .expect("the OS refused the singleton's thread")
        };
        ProcessSingleton {
            socket,
            listening: Some(Listening {
                address,
                ended,
                thread,
            }),
            waker,
            starts,
            _lock: lock,
        }
    }

    /// `waker` woken for each start that arrives from now on.
    pub fn wakes(&self, waker: Waker) {
        *self.waker.lock().expect("nothing panics holding it") = Some(waker);
    }

    /// The next start handed to this host.
    pub fn next(&self) -> Option<SecondStart> {
        self.starts.try_recv().ok()
    }

    /// No start is taken any more: one that arrives, or that nobody answered, waits for the directory itself.
    pub fn finishing(&mut self) {
        let Some(l) = self.listening.take() else {
            return;
        };
        write_socket(
            &self.socket,
            &format!("{FINISHING}\n{}\n", std::process::id()),
        );
        l.ended.store(true, Ordering::SeqCst);
        // The accept blocks until a process connects; this one does.
        if connect(&l.address).is_ok() {
            l.thread.join().expect("the singleton's thread panicked");
        }
        while self.next().is_some() {}
    }
}

impl Drop for ProcessSingleton {
    fn drop(&mut self) {
        self.finishing();
        std::fs::remove_file(&self.socket)
            .unwrap_or_else(|e| panic!("{} cannot be removed: {e}", self.socket.display()));
    }
}

/// Each process that connects to `listener` read on a thread of its own, so one that says nothing delays no other,
/// until `ended`.
fn listen(
    listener: &Listener,
    ended: &AtomicBool,
    to: &Sender<SecondStart>,
    waker: &Arc<Mutex<Option<Waker>>>,
) {
    loop {
        let accepted = listener.accept();
        if ended.load(Ordering::SeqCst) {
            return;
        }
        let Ok(mut stream) = accepted else {
            std::thread::sleep(RETRY_EVERY);
            continue;
        };
        let (to, waker) = (to.clone(), waker.clone());
        std::thread::spawn(move || {
            let mut line = String::new();
            let read = BufReader::new((&mut stream).take(MESSAGE_MAX)).read_line(&mut line);
            let start = read.ok().and_then(|_| Start::parse(&line));
            let Some(start) = start else { return };
            if to.send(SecondStart { start, stream }).is_ok()
                && let Some(w) = &*waker.lock().expect("nothing panics holding it")
            {
                w.wake();
            }
        });
    }
}

/// `SingletonSocket` written whole by rename, so a start reads the old one or the new one.
fn write_socket(path: &Path, text: &str) {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .unwrap_or_else(|e| panic!("{} cannot be written: {e}", path.display()));
}

fn open_lock(path: &Path) -> File {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .unwrap_or_else(|e| panic!("the lock {} cannot be opened: {e}", path.display()))
}

/// Whether this process now holds `f`'s lock. A file system with no locks is refused: two hosts could write one
/// profile on it.
fn try_lock(f: &File) -> bool {
    match f.try_lock() {
        Ok(()) => true,
        Err(TryLockError::WouldBlock) => false,
        Err(TryLockError::Error(e)) => panic!("the user data directory takes no lock: {e}"),
    }
}

/// The lock on a store that a finishing host still writes after it let go of the user data directory. Held until it
/// is dropped, or its process ends.
pub struct StoreLock(#[allow(dead_code, reason = "held, never read")] File);

impl StoreLock {
    /// The lock at `path`, held by this process now, or once its holder let go of it: then a thread that waits
    /// hands it on and wakes `waker`.
    pub fn take(path: &Path, waker: Waker) -> Result<StoreLock, Receiver<StoreLock>> {
        let f = open_lock(path);
        if try_lock(&f) {
            return Ok(StoreLock(f));
        }
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("store lock".to_owned())
            .spawn(move || {
                f.lock()
                    .unwrap_or_else(|e| panic!("the store's lock cannot be waited for: {e}"));
                if tx.send(StoreLock(f)).is_ok() {
                    waker.wake();
                }
            })
            .expect("the OS refused the lock's thread");
        Err(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Dir {
            let d = std::env::temp_dir().join(format!("singleton-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            Dir(d)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn start(seed: &str) -> Start {
        Start {
            window: true,
            seed: Some(seed.to_owned()),
        }
    }

    fn held(a: Asked) -> ProcessSingleton {
        let Asked::Held(p) = a else {
            panic!("a directory nobody holds is taken")
        };
        p
    }

    /// The next start `p` is handed, which another thread sends.
    fn next(p: &ProcessSingleton) -> SecondStart {
        loop {
            if let Some(s) = p.next() {
                return s;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_second_start_hands_its_address_over() {
        let d = Dir::new("hand");
        let p = held(ask(&d.0, &start("https://a.example/")));
        let dir = d.0.clone();
        let second = std::thread::spawn(move || ask(&dir, &start("https://b.example/")));
        let s = next(&p);
        assert_eq!(s.start, start("https://b.example/"));
        s.opened();
        assert!(matches!(second.join().expect("the start"), Asked::Handed));
        let dir = d.0.clone();
        let second = std::thread::spawn(move || ask(&dir, &start("b")));
        let mut s = next(&p);
        s.wait();
        s.refused("no window\nhere");
        let Asked::Refused(why) = second.join().expect("the start") else {
            panic!("a refused start states why")
        };
        assert_eq!(why, "no window here");
    }

    #[test]
    fn a_start_takes_what_a_finishing_host_lets_go_of() {
        let d = Dir::new("finish");
        let mut p = held(ask(&d.0, &start("a")));
        let dir = d.0.clone();
        let second = std::thread::spawn(move || ask(&dir, &start("b")));
        // The start this host was handed and never answered asks again.
        while p.starts.recv().is_err() {}
        p.finishing();
        assert!(matches!(
            second.join().expect("the start"),
            Asked::Finishing
        ));
        assert!(matches!(ask(&d.0, &start("b")), Asked::Finishing));
        drop(p);
        held(ask(&d.0, &start("b")));
    }

    #[test]
    fn a_dead_holders_directory_is_taken_over() {
        let d = Dir::new("dead");
        std::fs::create_dir_all(&d.0).expect("the directory");
        std::fs::write(d.0.join("SingletonLock"), "").expect("a lock nobody holds");
        std::fs::write(d.0.join("SingletonSocket"), "/nowhere/at/all\n1\n").expect("its socket");
        held(ask(&d.0, &start("a")));
    }

    #[test]
    fn a_store_lock_is_waited_for() {
        let d = Dir::new("store");
        std::fs::create_dir_all(&d.0).expect("the directory");
        let path = d.0.join("Park Documents Lock");
        let pump = apiclient_sandbox::pump::Pump::new();
        let Ok(first) = StoreLock::take(&path, pump.waker()) else {
            panic!("a free lock is taken at once")
        };
        let Err(rx) = StoreLock::take(&path, pump.waker()) else {
            panic!("a held lock is waited for")
        };
        assert!(rx.try_recv().is_err());
        drop(first);
        rx.recv().expect("the lock, once it is free");
    }
}
