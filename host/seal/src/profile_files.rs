//! The small files of the profile: what each has is the text of one store of the trusted zone, which is in memory whole. A file is read once as its
//! store begins, and written by a thread that has the keys of all of them, so that no frame of the window waits for the disk. A file that does not
//! open stays as it is, and nothing is written in its place until the person has it go.
//!
//! A version before kept them open and had no key. So an open file is taken as it is, and sealed at once, in the start that makes the key, and in no other:
//! from then on it was put there by somebody who cannot seal, and does not open. Two limits: on Windows, and where a file of the profile is the key, who
//! deletes that and all that is sealed has made a profile of a version before; and on macOS, and on Linux with a keyring, one key is of all profiles of the
//! person, so the open files of a second one do not open.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Error, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use apiclient_net_stack::json_object;
use apiclient_sandbox::os_crypt::{Keys, NoKey, StoreKey, key_of};
use apiclient_sandbox::platform::replaces;

use crate::{Place, Records, by_either, puts};

/// More than any store has.
const MOST: usize = 1 << 30;

/// What the thread has of a file.
struct Own {
    key: StoreKey,
    /// None where the next record is the first, for which the whole text is needed.
    place: Option<Place>,
    is_failing: Arc<AtomicBool>,
}

enum Job {
    /// The file is one of the thread's from now on.
    Opens(Own),
    /// This is all that it has.
    Is(String),
    /// This goes behind what it has.
    Adds(String),
    Goes,
}

enum Message {
    Of(PathBuf, Job),
    /// Hears of it once all before it is on the disk.
    Through(Sender<()>),
    Ends,
}

fn name(path: &Path) -> &str {
    let name = path.file_name().and_then(|name| name.to_str());
    name.expect("the profile names its files")
}

fn says(path: &Path, why: &str) {
    eprintln!(
        "[host] @PROFILEFILE {}",
        json_object!("name": name(path), "why": why)
    );
}

fn goes(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(why) if why.kind() != ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

impl Own {
    fn does(&mut self, path: &Path, job: Job) -> std::io::Result<()> {
        // Behind what was cut off nothing opens: until it is written whole again nothing is added.
        let place = self.place.take();
        let mut bytes = Vec::new();
        let place = match job {
            Job::Opens(..) => unreachable!("it was opened"),
            Job::Goes => {
                goes(path)?;
                None
            }
            Job::Is(text) => {
                let mut place = None;
                puts(
                    &mut bytes,
                    &self.key.key,
                    name(path),
                    &mut place,
                    text.as_bytes(),
                );
                std::fs::create_dir_all(path.parent().expect("it is in the profile"))?;
                replaces(path, &bytes)?;
                place
            }
            Job::Adds(text) => {
                let mut place = Some(place.ok_or_else(|| Error::other("it was cut off"))?);
                puts(
                    &mut bytes,
                    &self.key.key,
                    name(path),
                    &mut place,
                    text.as_bytes(),
                );
                let mut file = File::options().append(true).open(path)?;
                file.write_all(&bytes)?;
                place
            }
        };
        self.place = place;
        Ok(())
    }
}

fn runs(messages: &Receiver<Message>) {
    let mut all: HashMap<PathBuf, Own> = HashMap::new();
    loop {
        let (path, job) = match messages.recv() {
            Ok(Message::Of(path, job)) => (path, job),
            Ok(Message::Through(to)) => {
                // Who asked may be gone.
                let _ = to.send(());
                continue;
            }
            Ok(Message::Ends) | Err(_) => return,
        };
        if let Job::Opens(own) = job {
            all.insert(path, own);
            continue;
        }
        let own = all.get_mut(&path).expect("a file is opened first");
        let done = own.does(&path, job);
        if let Err(why) = &done {
            says(&path, &why.to_string());
        }
        own.is_failing.store(done.is_err(), Ordering::Relaxed);
    }
}

/// The thread that writes them.
pub struct ProfileFiles {
    to: Sender<Message>,
    thread: Option<JoinHandle<()>>,
}

/// With what a store begins: the thread, and the keys of the profile, of which it draws its own.
pub type With<'a> = (&'a ProfileFiles, &'a Result<Keys, NoKey>);

impl ProfileFiles {
    pub fn start() -> ProfileFiles {
        let (to, messages) = channel();
        let thread = std::thread::Builder::new().name("profile files".to_owned());
        let thread = thread.spawn(move || runs(&messages));
        ProfileFiles {
            to,
            thread: Some(thread.expect("the OS refused a thread")),
        }
    }

    /// Waits until all that the stores gave by now is on the disk.
    pub fn is_through(&self) {
        let (to, through) = channel();
        if self.to.send(Message::Through(to)).is_ok() {
            // An error is a thread that has ended, behind all that it had.
            let _ = through.recv();
        }
    }

    /// The session is over: all that the stores gave is on the disk behind this, and they give nothing more.
    pub fn ends(&mut self) {
        if let Some(thread) = self.thread.take() {
            let _ = self.to.send(Message::Ends);
            let _ = thread.join();
        }
    }
}

impl Drop for ProfileFiles {
    fn drop(&mut self) {
        self.ends();
    }
}

/// How what a store has is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Kept,
    /// The file has something that did not open. It stays, and nothing is written.
    Unopened,
    /// There is no key for it, so what the store has is gone with the session.
    NoKey,
    /// The disk did not take what was written last.
    Failing,
}

/// The file of one store.
pub struct StoreFile {
    path: PathBuf,
    to: Sender<Message>,
    standing: Standing,
    is_failing: Arc<AtomicBool>,
}

enum Found<T> {
    Nothing,
    /// With its text, which is to be written anew where that is said, and where the next record goes.
    Is(T, String, bool, Option<Place>),
    Unopened,
}

/// `is_first`: it may be open. `reads`: what a text is to the store, or none where it is none of its own.
fn found<T>(
    path: &Path,
    (key, is_first): (Option<&StoreKey>, bool),
    reads: impl Fn(&str) -> Option<T>,
) -> Found<T> {
    let bytes = match crate::read(path, MOST) {
        Ok(bytes) if bytes.is_empty() => return Found::Nothing,
        Ok(bytes) => bytes,
        Err(why) if why.kind() == ErrorKind::NotFound => return Found::Nothing,
        Err(why) => {
            says(path, &why.to_string());
            return Found::Unopened;
        }
    };
    let opens = |key: &_| {
        let mut records = Records::of(name(path), &bytes);
        let mut text = records.next(key)?;
        while let Some(more) = records.next(key) {
            text.extend(more);
        }
        Some((text, !records.is_whole(), records.place()))
    };
    let sealed = key.and_then(|key| by_either(key, opens));
    let text = match sealed {
        Some(((text, is_cut, place), is_before)) => Some((text, is_cut || is_before, place)),
        None if is_first => Some((bytes, true, None)),
        None => None,
    };
    let own = text.and_then(|(text, is_old, place)| {
        let text = String::from_utf8_lossy(&text).into_owned();
        Some((reads(&text)?, text, is_old, place))
    });
    match own {
        Some((of, text, is_old, place)) => Found::Is(of, text, is_old, place),
        None => {
            says(path, "it does not open");
            Found::Unopened
        }
    }
}

impl StoreFile {
    /// The file at `path`, which need not exist yet, and what it has for the store.
    pub fn open<T>(
        path: PathBuf,
        (files, keys): With<'_>,
        reads: impl Fn(&str) -> Option<T>,
    ) -> (StoreFile, Option<T>) {
        let key = key_of(keys, name(&path));
        let is_first = keys.as_ref().is_ok_and(|keys| keys.is_new);
        let found = found(&path, (key.as_ref().ok(), is_first), reads);
        let mut file = StoreFile {
            path,
            to: files.to.clone(),
            standing: Standing::Unopened,
            is_failing: Arc::default(),
        };
        let (of, anew, place) = match found {
            Found::Unopened => return (file, None),
            Found::Nothing => (None, None, None),
            Found::Is(of, text, is_old, place) => (Some(of), is_old.then_some(text), place),
        };
        file.begins(key, place);
        if let Some(text) = anew {
            file.is(text);
        }
        (file, of)
    }

    /// One that keeps nothing.
    pub fn nowhere() -> StoreFile {
        StoreFile {
            path: PathBuf::new(),
            to: channel().0,
            standing: Standing::NoKey,
            is_failing: Arc::default(),
        }
    }

    fn begins(&mut self, key: Result<StoreKey, NoKey>, place: Option<Place>) {
        self.standing = match key {
            Ok(key) => {
                self.is_failing = Arc::default();
                let is_failing = self.is_failing.clone();
                self.standing = Standing::Kept;
                self.says(Job::Opens(Own {
                    key,
                    place,
                    is_failing,
                }));
                Standing::Kept
            }
            Err(_) => Standing::NoKey,
        };
    }

    fn says(&self, job: Job) {
        if self.standing == Standing::Kept {
            let to = self.to.send(Message::Of(self.path.clone(), job));
            assert!(to.is_ok(), "the thread ends behind the session");
        }
    }

    pub fn standing(&self) -> Standing {
        match self.standing {
            Standing::Kept if self.is_failing.load(Ordering::Relaxed) => Standing::Failing,
            of => of,
        }
    }

    /// This is all that the store has.
    pub fn is(&self, text: String) {
        self.says(Job::Is(text));
    }

    /// The store has this behind what it had. Where the file is `Failing` that is not enough: it is to be given all.
    pub fn adds(&self, text: String) {
        self.says(Job::Adds(text));
    }

    /// The store has nothing.
    pub fn goes(&self) {
        self.says(Job::Goes);
    }

    /// Nothing is written over what stands there, which goes with a file beside it that did not open.
    pub fn stays(&mut self) {
        self.standing = Standing::Unopened;
    }

    /// The person has all go that the file has, also what did not open. `keys`: those of the profile, for one that had none.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        if self.standing == Standing::Kept {
            return self.goes();
        }
        if let Err(why) = goes(&self.path) {
            return says(&self.path, &why.to_string());
        }
        self.begins(key_of(keys, name(&self.path)), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);

    impl Dir {
        fn new(of: &str) -> Dir {
            let dir = format!("profile-files-{}-{of}", std::process::id());
            let dir = std::env::temp_dir().join(dir);
            let _ = std::fs::remove_dir_all(&dir);
            Dir(dir)
        }

        fn path(&self) -> PathBuf {
            self.0.join("Store")
        }

        fn bytes(&self) -> Vec<u8> {
            std::fs::read(self.path()).expect("it was written")
        }

        /// What the store found, how it stood then, and how it did once the store had done this with it.
        fn session(
            &self,
            keys: &Result<Keys, NoKey>,
            does: impl FnOnce(&mut StoreFile),
        ) -> (Option<String>, Standing, Standing) {
            let mut files = ProfileFiles::start();
            let reads = |text: &str| text.starts_with("one").then(|| text.to_owned());
            let (mut file, found) = StoreFile::open(self.path(), (&files, keys), reads);
            let before = file.standing();
            does(&mut file);
            files.ends();
            (found, before, file.standing())
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const KEPT: Standing = Standing::Kept;

    #[test]
    fn a_store_has_its_text_again() {
        let (dir, keys) = (Dir::new("again"), Ok(Keys::of_session()));
        let first = dir.session(&keys, |file| {
            file.is("one ".to_owned());
            file.adds("two ".to_owned());
        });
        assert_eq!(first, (None, KEPT, KEPT));
        let second = dir.session(&keys, |file| file.adds("three".to_owned()));
        assert_eq!(second, (Some("one two ".to_owned()), KEPT, KEPT));
        assert!(
            !dir.bytes()
                .windows(3)
                .any(|of| of == b"one" || of == b"two")
        );
        // The browser ended as it wrote.
        let bytes = dir.bytes();
        std::fs::write(dir.path(), &bytes[..bytes.len() - 1]).expect("the same file");
        for _ in 0..2 {
            let (found, ..) = dir.session(&keys, |_| {});
            assert_eq!(found.as_deref(), Some("one two "));
        }
        dir.session(&keys, |file| file.goes());
        assert!(!dir.path().exists());
    }

    #[test]
    fn what_does_not_open_stays_until_the_person_has_it_go() {
        let (dir, keys) = (Dir::new("stays"), Ok(Keys::of_session()));
        dir.session(&keys, |file| file.is("one".to_owned()));
        let bytes = dir.bytes();
        let other = Ok(Keys::of_session());
        let no_key = Err(NoKey {
            why: "it is asleep".to_owned(),
            is_lost: false,
        });
        for keys in [&other, &no_key] {
            let of = dir.session(keys, |file| {
                file.is("one more".to_owned());
                file.adds("two".to_owned());
                file.goes();
            });
            assert_eq!(of, (None, Standing::Unopened, Standing::Unopened));
            assert!(dir.bytes() == bytes);
        }
        let (found, ..) = dir.session(&keys, |_| {});
        assert_eq!(found.as_deref(), Some("one"));
        let of = dir.session(&no_key, |file| file.clears(&no_key));
        assert_eq!(of, (None, Standing::Unopened, Standing::NoKey));
        assert!(!dir.path().exists());
        dir.session(&other, |file| file.is("one".to_owned()));
        let of = dir.session(&keys, |file| {
            file.clears(&keys);
            file.is("one anew".to_owned());
        });
        assert_eq!(of, (None, Standing::Unopened, KEPT));
        let (found, ..) = dir.session(&keys, |_| {});
        assert_eq!(found.as_deref(), Some("one anew"));
    }

    #[test]
    fn an_open_file_is_taken_in_the_start_that_makes_the_key_alone() {
        let (dir, mut first) = (Dir::new("before"), Keys::of_session());
        first.is_new = true;
        let mut keys = Ok(first);
        std::fs::create_dir_all(&dir.0).expect("a directory");
        std::fs::write(dir.path(), "one of before").expect("a file");
        for _ in 0..2 {
            let (found, ..) = dir.session(&keys, |_| {});
            assert_eq!(found.as_deref(), Some("one of before"));
            assert!(!dir.bytes().starts_with(b"one"));
            keys.as_mut().expect("they are there").is_new = false;
        }
        std::fs::write(dir.path(), "one of somebody").expect("a file");
        let (found, before, _) = dir.session(&keys, |file| file.is("one".to_owned()));
        assert_eq!((found, before), (None, Standing::Unopened));
        assert_eq!(dir.bytes(), b"one of somebody");
        std::fs::write(dir.path(), "").expect("a file");
        assert_eq!(dir.session(&keys, |_| {}), (None, KEPT, KEPT));
    }

    #[test]
    fn what_the_disk_did_not_take_is_said_until_it_takes_all() {
        let (dir, keys) = (Dir::new("failing"), Ok(Keys::of_session()));
        let of = dir.session(&keys, |file| {
            file.is("one".to_owned());
            file.goes();
            file.adds("two".to_owned());
        });
        assert_eq!(of, (None, KEPT, Standing::Failing));
        let of = dir.session(&keys, |file| {
            file.adds("two".to_owned());
            file.is("one two".to_owned());
        });
        assert_eq!(of, (None, KEPT, KEPT));
    }
}
