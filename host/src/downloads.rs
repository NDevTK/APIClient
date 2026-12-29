//! HTML §4.6.6 Downloading resources, "handle as a download": what a server sends to be kept, and what the browser does not show, becomes a file of
//! the person's. Each is written by a thread of its own, since a disk may take as long as it likes, and no more comes of its body than was
//! written. Until it is whole it has another name (Chromium's `.crdownload`), and nothing opens it.
//!
//! Residual. Not covered: a download that goes on in another session, and the note that Windows and macOS keep of a file that came from outside
//! (Zone.Identifier, com.apple.quarantine), by which they ask before they run it. The next diffs build: the list as a store of the profile's
//! with ranges asked for, and the note as an interface of the platform's. Absence shows as: a file that is gone where the window closed too
//! early, and a program that Windows starts without a question.

use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use apiclient_messages::visit::Saved;
use apiclient_net::stream::FromStream;
use apiclient_sandbox::pump::Waker;
use url::Url;

use crate::download_name::{self, Asked};
use crate::solving::Root;
use crate::visit::essence;

/// How much of the files that pages have themselves may wait for the disk, for each.
const WAITING: u64 = 512 << 20;

/// How many bytes a name may have in a directory of the systems that we run on, and what is left of them to a number and the ending.
const LONGEST: usize = 255 - "2147483647 ().crdownload".len();

/// What the window says of one, or of a text that the solver panel put on the clipboard.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    /// None: of a text.
    pub number: Option<u32>,
    pub name: String,
    pub said: String,
    /// It still comes, and the person may end it.
    pub is_running: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum State {
    Runs,
    Kept(PathBuf),
    Failed(String),
}

/// Where the rest of a body comes from.
pub enum From {
    /// All of it is there.
    Nobody,
    /// The send of this number.
    Stream(u64),
    /// This document, by the number that the file has there.
    Page(Root, u32),
}

struct Download {
    name: String,
    /// The hosts of the sites that it is of: that of its address, and that of the page that it was kept from.
    of: Vec<String>,
    got: u64,
    /// How much of a page's file came, written or not.
    came: u64,
    /// How large it will be, where the server said it.
    whole: Option<u64>,
    state: State,
    /// So many of the first bytes were there as it began, which the send was told are taken.
    before: usize,
    /// To its thread, which gives it up where this is dropped before the end.
    pieces: Option<Sender<Piece>>,
    /// The send whose body it is, until that has ended.
    stream: Option<u64>,
    /// The document whose file it is, until all of that came.
    page: Option<(Root, u32)>,
}

enum Piece {
    Bytes(Vec<u8>),
    Whole,
}

enum Said {
    /// It has this name in the directory.
    Named(String),
    Wrote(usize),
    Kept(PathBuf),
    Failed(io::Error),
}

pub struct Downloads {
    dir: PathBuf,
    session: Waker,
    all: BTreeMap<u32, Download>,
    /// Each with the number of its download.
    says: Sender<(u32, Said)>,
    said: Receiver<(u32, Said)>,
    number: u32,
    threads: Vec<JoinHandle<()>>,
}

impl Downloads {
    /// Into this directory. `session` is woken where a thread has something to say.
    pub fn new(dir: PathBuf, session: Waker) -> Downloads {
        let (says, said) = channel();
        Downloads {
            dir,
            session,
            all: BTreeMap::new(),
            says,
            said,
            number: 0,
            threads: Vec::new(),
        }
    }

    /// Begins one of this name (`download_name`) and of these sites with what of its body is there.
    pub fn begins(
        &mut self,
        (name, of_sites): (&str, Vec<String>),
        whole: Option<u64>,
        body: Vec<u8>,
        from: From,
    ) {
        let (stream, page) = match from {
            From::Nobody => (None, None),
            From::Stream(send) => (Some(send), None),
            From::Page(root, number) => (None, Some((root, number))),
        };
        self.number += 1;
        let number = self.number;
        let (pieces, came) = channel();
        let (say, waker) = (self.says.clone(), self.session.clone());
        let (dir, own) = (self.dir.clone(), name.to_owned());
        let tell = move |said| {
            // The session may have ended.
            if say.send((number, said)).is_ok() {
                waker.wake();
            }
        };
        let of = move || {
            let kept = writes(&dir, &own, &came, &tell);
            match kept {
                Ok(Some(path)) => tell(Said::Kept(path)),
                Ok(None) => {}
                Err(why) => tell(Said::Failed(why)),
            }
        };
        let thread = std::thread::Builder::new().name("download".to_owned());
        let thread = thread.spawn(of);
        // Those that ended have nothing to be waited for.
        self.threads.retain(|thread| !thread.is_finished());
        self.threads
            .push(thread.expect("the OS refused a download's thread"));
        let mut download = Download {
            name: name.to_owned(),
            of: of_sites,
            got: 0,
            came: 0,
            whole,
            state: State::Runs,
            before: body.len(),
            pieces: Some(pieces),
            stream,
            page,
        };
        download.has(Piece::Bytes(body));
        if stream.is_none() && page.is_none() {
            download.has(Piece::Whole);
        }
        self.all.insert(number, download);
    }

    /// The next piece of a file that a document of these sites has came, or the first, which begins it.
    pub fn saves(&mut self, (root, of_sites): (Root, Vec<String>), piece: &Saved) {
        let by = (root, piece.number);
        if piece.from == 0 {
            let url = Url::parse(&piece.address, None);
            let Some(url) = url.filter(|url| url.scheme() == "blob") else {
                return;
            };
            let asked = Asked {
                url: &url,
                disposition: None,
                suggested: &piece.name,
                kind: essence(&piece.kind),
            };
            let name = download_name::of(&asked, cfg!(windows));
            self.begins(
                (&name, of_sites),
                Some(piece.whole.into()),
                Vec::new(),
                From::Page(by.0, by.1),
            );
        }
        let own = self.all.values_mut().find(|of| of.page == Some(by));
        let Some(own) = own else {
            return;
        };
        own.came += piece.bytes.len() as u64;
        if own.came - own.got > WAITING {
            return own.fails("the page gave more at once than the disk takes".to_owned());
        }
        own.has(Piece::Bytes(piece.bytes.to_vec()));
        if own.came >= piece.whole.into() {
            own.page = None;
            own.has(Piece::Whole);
        }
    }

    /// The document is gone, and with it what did not come yet of its files.
    pub fn page_goes(&mut self, root: Root) {
        let its = |of: &&mut Download| of.page.is_some_and(|(page, _)| page == root);
        for own in self.all.values_mut().filter(its) {
            own.fails("the page was left before it was whole".to_owned());
        }
    }

    /// Nothing came of what a link at this address in a page of these sites has the person keep.
    pub fn fails(&mut self, (address, of_sites): (&str, Vec<String>), why: &str) {
        self.number += 1;
        self.all.insert(
            self.number,
            Download {
                name: address.to_owned(),
                of: of_sites,
                got: 0,
                came: 0,
                whole: None,
                state: State::Failed(why.to_owned()),
                before: 0,
                pieces: None,
                stream: None,
                page: None,
            },
        );
    }

    /// The session ends, and leaves nothing half written.
    pub fn end(&mut self) {
        self.all.clear();
        for thread in self.threads.drain(..) {
            thread.join().expect("a download's thread says what fails");
        }
    }

    /// This came of the body of a send, or it ended. Whether that is one of a download.
    pub fn hears(&mut self, send: u64, event: &FromStream) -> bool {
        let own = self.all.values_mut().find(|of| of.stream == Some(send));
        let Some(own) = own else {
            return false;
        };
        match event {
            FromStream::Bytes(bytes) => own.has(Piece::Bytes(bytes.clone())),
            FromStream::Ended(Ok(_)) => {
                own.stream = None;
                own.has(Piece::Whole);
            }
            FromStream::Ended(Err(why)) => {
                own.stream = None;
                own.fails(format!("the connection ended: {why:?}"));
            }
        }
        true
    }

    /// The site of this host locks: nothing is said any more of what is over. One that still comes is the person's, who asked for it, and is said
    /// until it is whole.
    pub fn forgets(&mut self, host: &str) {
        self.all
            .retain(|_, of| of.state == State::Runs || !of.of.iter().any(|own| own == host));
    }

    /// Takes what the threads said, if anything. How many bytes of which send were written, and the sends of which nothing more is wanted.
    pub fn goes_on(
        &mut self,
        is_locked: impl Fn(&str) -> bool,
    ) -> Option<Vec<(u64, Option<usize>)>> {
        let (mut out, mut is_new) = (Vec::new(), false);
        while let Ok((number, said)) = self.said.try_recv() {
            is_new = true;
            let Some(own) = self.all.get_mut(&number) else {
                continue;
            };
            match said {
                Said::Named(name) => own.name = name,
                Said::Wrote(bytes) => {
                    own.got += bytes as u64;
                    let before = own.before.min(bytes);
                    own.before -= before;
                    out.extend(own.stream.map(|send| (send, Some(bytes - before))));
                }
                Said::Kept(_) if own.of.iter().any(|of| is_locked(of)) => {
                    self.all.remove(&number);
                }
                Said::Kept(path) => (own.state, own.pieces) = (State::Kept(path), None),
                Said::Failed(why) => {
                    out.extend(own.stream.take().map(|send| (send, None)));
                    own.fails(why.to_string());
                }
            }
        }
        is_new.then_some(out)
    }

    /// The person wants to see no more of it, and none of it where it still comes. The send of its body, if there is one.
    pub fn ends(&mut self, number: u32) -> Option<u64> {
        self.all.remove(&number).and_then(|of| of.stream)
    }

    /// The last ones first.
    pub fn lines(&self) -> Vec<Line> {
        let all = self.all.iter().rev();
        let line = |(number, of): (&u32, &Download)| Line {
            number: Some(*number),
            name: of.name.clone(),
            said: of.said(),
            is_running: of.state == State::Runs,
        };
        all.map(line).collect()
    }
}

impl Download {
    fn has(&mut self, piece: Piece) {
        // One whose thread ended says why next.
        if let Some(pieces) = &self.pieces {
            let _ = pieces.send(piece);
        }
    }

    fn fails(&mut self, why: String) {
        (self.state, self.pieces, self.page) = (State::Failed(why), None, None);
    }

    fn said(&self) -> String {
        match (&self.state, self.whole) {
            (State::Runs, Some(whole)) if whole >= self.got => {
                format!("{} of {}", size(self.got), size(whole))
            }
            (State::Runs, _) => size(self.got),
            (State::Kept(path), _) => {
                let dir = path.parent().unwrap_or(path);
                format!("{} in {}", size(self.got), dir.display())
            }
            (State::Failed(why), _) => format!("Not kept: {why}"),
        }
    }
}

pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let (mut of, mut unit) = (bytes as f64 / 1024.0, 0);
    while of >= 1023.95 && unit + 1 < UNITS.len() {
        (of, unit) = (of / 1024.0, unit + 1);
    }
    format!("{of:.1} {}", UNITS[unit])
}

/// Writes one, and gives it its name once it is whole. Where it was put, or none where nobody wants it any more.
fn writes(
    dir: &Path,
    name: &str,
    came: &Receiver<Piece>,
    tell: &impl Fn(Said),
) -> io::Result<Option<PathBuf>> {
    std::fs::create_dir_all(dir)?;
    let (partial, mut file) = begins(dir, name, tell)?;
    let all = fills(&mut file, came, tell);
    drop(file);
    if !matches!(all, Ok(true)) {
        std::fs::remove_file(&partial)?;
        return all.map(|_| None);
    }
    // The name is taken before the file moves there, so nobody else's is lost.
    let (path, _) = free(dir, name, "")?;
    std::fs::rename(&partial, &path)?;
    Ok(Some(path))
}

fn begins(dir: &Path, name: &str, tell: &impl Fn(Said)) -> io::Result<(PathBuf, File)> {
    let (path, file) = free(dir, name, ".crdownload")?;
    let own = path.file_stem().unwrap_or_default().to_string_lossy();
    tell(Said::Named(own.into_owned()));
    Ok((path, file))
}

/// Whether it came whole.
fn fills(file: &mut File, came: &Receiver<Piece>, tell: &impl Fn(Said)) -> io::Result<bool> {
    loop {
        match came.recv() {
            Ok(Piece::Bytes(bytes)) => {
                file.write_all(&bytes)?;
                tell(Said::Wrote(bytes.len()));
            }
            Ok(Piece::Whole) => {
                file.sync_all()?;
                return Ok(true);
            }
            Err(_) => return Ok(false),
        }
    }
}

/// A new file of this name, or of the first that is free with a number behind it, as Chrome puts it there: `name (1).txt`.
fn free(dir: &Path, name: &str, ending: &str) -> io::Result<(PathBuf, File)> {
    let (stem, dot) = match name.rfind('.').filter(|at| *at > 0) {
        Some(at) => name.split_at(at),
        None => (name, ""),
    };
    // What is behind the last dot is no extension where it is that long.
    let (stem, dot) = if dot.len() > LONGEST / 2 {
        (name, "")
    } else {
        (stem, dot)
    };
    let stem = shorter(stem, LONGEST - dot.len());
    for number in 0_u32.. {
        let more = if number == 0 {
            String::new()
        } else {
            format!(" ({number})")
        };
        let whole = format!("{stem}{more}{dot}");
        // One that is there whole keeps its name from the one that begins.
        if !ending.is_empty() && dir.join(&whole).symlink_metadata().is_ok() {
            continue;
        }
        let path = dir.join(format!("{whole}{ending}"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {}
            Err(why) => return Err(why),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn shorter(text: &str, most: usize) -> &str {
    let mut end = text.len().min(most);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_sandbox::pump::Pump;

    fn written(dir: &Path, name: &str, pieces: Vec<Piece>) -> io::Result<Option<PathBuf>> {
        let (say, came) = channel();
        pieces
            .into_iter()
            .for_each(|of| say.send(of).expect("it hears"));
        drop(say);
        writes(dir, name, &came, &|_| {})
    }

    #[test]
    fn a_file_has_its_name_once_it_is_whole() {
        let dir = std::env::temp_dir().join(format!("downloads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a directory");
        let bytes = |of: &str| Piece::Bytes(of.as_bytes().to_vec());
        let whole = || vec![bytes("one "), bytes("two"), Piece::Whole];
        let names = |of: &Path| {
            let all = std::fs::read_dir(of).expect("it is there");
            let mut all: Vec<_> = all.map(|of| of.expect("one").file_name()).collect();
            all.sort();
            all
        };
        for name in ["a.txt", "a (1).txt", "a (2).txt"] {
            let path = written(&dir, "a.txt", whole())
                .expect("it is written")
                .expect("whole");
            assert_eq!(path, dir.join(name));
            assert_eq!(std::fs::read(path).expect("it is there"), b"one two");
        }
        // One that nobody wants any more leaves nothing.
        assert_eq!(
            written(&dir, "b", vec![bytes("one")]).expect("no error"),
            None
        );
        assert_eq!(names(&dir), ["a (1).txt", "a (2).txt", "a.txt"]);
        let long = format!("{}.txt", "\u{e4}".repeat(300));
        let path = written(&dir, &long, whole())
            .expect("it is written")
            .expect("whole");
        assert!(path.to_string_lossy().ends_with("\u{e4}.txt"));
        std::fs::remove_dir_all(&dir).expect("ours");
    }

    #[test]
    fn a_site_that_locks_leaves_no_word_but_of_what_still_comes() {
        let dir = std::env::temp_dir().join(format!("downloads-locks-{}", std::process::id()));
        let mut all = Downloads::new(dir.clone(), Pump::new().waker());
        let names = |all: &Downloads| {
            all.lines()
                .into_iter()
                .map(|of| of.name)
                .collect::<Vec<_>>()
        };
        let of = |name: &'static str, site: &str| (name, vec![site.to_owned()]);
        all.begins(
            of("statement", "bank.test"),
            None,
            Vec::new(),
            From::Stream(1),
        );
        all.fails(of("https://bank.test/a", "bank.test"), "no");
        all.fails(of("https://shop.test/a", "shop.test"), "no");
        all.forgets("bank.test");
        assert_eq!(names(&all), ["https://shop.test/a", "statement"]);
        // It is whole behind the lock.
        assert!(all.hears(1, &FromStream::Bytes(b"all".to_vec())));
        all.all
            .get_mut(&1)
            .expect("it still comes")
            .has(Piece::Whole);
        while names(&all).len() > 1 {
            all.goes_on(|site| site == "bank.test");
            std::thread::yield_now();
        }
        assert_eq!(names(&all), ["https://shop.test/a"]);
        all.end();
        let kept = std::fs::read(dir.join("statement"));
        assert_eq!(kept.expect("the file is the person's"), b"all");
        std::fs::remove_dir_all(&dir).expect("ours");
    }

    #[test]
    fn a_size_is_said_in_the_largest_unit() {
        for (bytes, said) in [
            (0, "0 B"),
            (1023, "1023 B"),
            (1024, "1.0 KB"),
            (1_048_575, "1.0 MB"),
            (5 << 30, "5.0 GB"),
        ] {
            assert_eq!(size(bytes), said);
        }
    }
}
