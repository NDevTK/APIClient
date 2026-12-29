//! The window in which a person chooses files for a control of a page: HTML §4.10.5.1.17 File Upload state. It stands over the page as the other
//! dialogs of the zone do, and the page is given what was chosen and nothing of what was there to choose. A directory and the files are read by a
//! thread, since a disk may take as long as it likes.
//!
//! What is written in its field is what the names shown have in them, or a path where it has a separator.
//!
//! Residual. Not covered: the system's own window for that on Windows and macOS, the choice of a directory, and files that are too large for the
//! page's process to hold at once. The next diffs build: IFileOpenDialog and NSOpenPanel in the platform's layer; and the bytes as the page asks for
//! them. Absence shows as: a window without the person's own places in it, and a page that ends with a very large file.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf, is_separator};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::{Duration, Instant, UNIX_EPOCH};

use apiclient_sandbox::pump::Waker;
use apiclient_window::Key;

use crate::download_name::kind_of;
use crate::downloads::size;
use crate::own_text::Writer;
use crate::page_dialog::{CANCEL, End, Field, Row, Rows, Shown, Sign};
use crate::solving::{self, Root};
use crate::text_edit::{Points, TextEdit};

/// How many rows a page of the list is, for the keys.
pub const PAGE: usize = 10;

/// How much of a file is handed over at once, and how many such pieces wait for the page.
const PIECE: usize = 48 * 1024;
const WAITING: usize = 64;

/// HTML §4.10.5.1.17 The accept attribute: which files the control asks for first. The person may see all others.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Accept(Vec<String>);

impl Accept {
    pub fn of(text: &str) -> Accept {
        let all = text.split(',').map(|part| part.trim().to_ascii_lowercase());
        let is_one = |part: &String| match part.strip_prefix('.') {
            Some(extension) => !extension.is_empty(),
            None => part.split_once('/').is_some_and(|(of, _)| !of.is_empty()),
        };
        Accept(all.filter(is_one).collect())
    }

    fn takes(&self, name: &str) -> bool {
        let (name, kind) = (name.to_ascii_lowercase(), kind_of(name));
        let is_it = |part: &String| match (part.starts_with('.'), part.strip_suffix("/*")) {
            (true, _) => name.ends_with(&part[..]),
            (_, Some(class)) => kind.split('/').next() == Some(class),
            _ => kind == part,
        };
        self.0.is_empty() || self.0.iter().any(is_it)
    }
}

struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    bytes: u64,
    is_on: bool,
}

/// What came of an act of the person's.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Does {
    Nothing,
    /// It looks another way.
    Changed,
    Chose(Vec<PathBuf>),
}

pub struct FileChooser {
    /// The document that asked, and by which number.
    pub root: Root,
    pub number: u32,
    title: String,
    accept: Accept,
    is_several: bool,
    shows_all: bool,
    dir: PathBuf,
    all: Vec<Entry>,
    /// Why the directory could not be read.
    fault: Option<String>,
    written: TextEdit,
    /// The one of the rows that the keys are at, and the first that is seen.
    at: usize,
    first: usize,
    pressed: Option<(usize, Instant)>,
    session: Waker,
    reads: Option<Receiver<io::Result<Vec<Entry>>>>,
}

impl FileChooser {
    pub fn new(
        (root, number): (Root, u32),
        title: String,
        (accept, is_several): (Accept, bool),
        dir: &Path,
        session: Waker,
    ) -> FileChooser {
        let mut own = FileChooser {
            root,
            number,
            title,
            accept,
            is_several,
            shows_all: false,
            dir: PathBuf::new(),
            all: Vec::new(),
            fault: None,
            written: TextEdit::default(),
            at: 0,
            first: 0,
            pressed: None,
            session,
            reads: None,
        };
        own.goes_to(dir.to_owned());
        own
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn goes_to(&mut self, dir: PathBuf) {
        let (says, reads) = sync_channel(1);
        let (own, waker) = (dir.clone(), self.session.clone());
        let thread = std::thread::Builder::new().name("directory".to_owned());
        let thread = thread.spawn(move || {
            // Nobody may wait for it any more.
            if says.send(entries(&own)).is_ok() {
                waker.wake();
            }
        });
        thread.expect("the OS refused a thread for a directory");
        self.reads = Some(reads);
        (self.dir, self.all, self.fault) = (dir, Vec::new(), None);
        (self.at, self.first, self.pressed) = (0, 0, None);
        self.written = TextEdit::default();
    }

    /// Takes on what the thread read. Whether there was anything.
    pub fn hears(&mut self) -> bool {
        let Some(read) = self.reads.as_ref().and_then(|reads| reads.try_recv().ok()) else {
            return false;
        };
        self.reads = None;
        match read {
            Ok(all) => self.all = all,
            Err(why) => self.fault = Some(format!("This folder cannot be read: {why}.")),
        }
        true
    }

    /// Those of the entries that are shown, by their places among all.
    fn rows(&self) -> Vec<usize> {
        let written = self.written.text.to_lowercase();
        let is_path = written.contains(is_separator);
        let is_one = |entry: &Entry| {
            let is_hidden = entry.name.starts_with('.') && !written.starts_with('.');
            let has = is_path || entry.name.to_lowercase().contains(&written);
            let fits = entry.is_dir || self.shows_all || self.accept.takes(&entry.name);
            has && fits && !is_hidden
        };
        let all = self.all.iter().enumerate();
        all.filter(|(_, entry)| is_one(entry))
            .map(|(at, _)| at)
            .collect()
    }

    /// The first row leads up, where there is a directory above.
    fn has_above(&self) -> bool {
        self.dir.parent().is_some()
    }

    pub fn shown(&self) -> Shown {
        let above = self.has_above().then(|| Row {
            name: "..".to_owned(),
            writer: Writer::Page,
            end: End::Note(String::new()),
            sign: Some(Sign::Dir),
            mark: None,
        });
        let own = self.rows().into_iter().map(|at| {
            let entry = &self.all[at];
            Row {
                name: entry.name.clone(),
                writer: Writer::Page,
                end: End::Note(match entry.is_dir {
                    true => String::new(),
                    false => size(entry.bytes),
                }),
                sign: Some(if entry.is_dir { Sign::Dir } else { Sign::File }),
                mark: (self.is_several && !entry.is_dir).then_some(entry.is_on),
            }
        });
        let other = match self.shows_all {
            _ if self.accept.0.is_empty() => None,
            true => Some("Only files that the page asks for".to_owned()),
            false => Some("Show all files".to_owned()),
        };
        let place = self.dir.display().to_string();
        Shown {
            title: self.title.clone(),
            said: self.fault.clone().unwrap_or(place),
            ok: "Open".into(),
            cancel: Some(CANCEL.into()),
            is_question: false,
            on: None,
            fields: vec![Field {
                label: "Name",
                ..Field::plain(self.written.clone())
            }],
            at: 0,
            rows: Some(Rows {
                all: above.into_iter().chain(own).collect(),
                at: self.at,
                first: self.first,
                other,
            }),
            covers: false,
        }
    }

    fn count(&self) -> usize {
        self.rows().len() + usize::from(self.has_above())
    }

    /// The entry of a row, or none for the one that leads up.
    fn entry(&self, row: usize) -> Option<usize> {
        let at = row.checked_sub(self.has_above().into())?;
        self.rows().get(at).copied()
    }

    fn moves_to(&mut self, row: usize) {
        self.at = row.min(self.count().saturating_sub(1));
        self.first = self
            .first
            .clamp((self.at + 1).saturating_sub(PAGE), self.at);
    }

    /// The person turned the wheel by so many rows.
    pub fn turns(&mut self, by: i32) -> Does {
        let most = self.count().saturating_sub(PAGE);
        let first = self.first.saturating_add_signed(by as isize).min(most);
        match std::mem::replace(&mut self.first, first) == first {
            true => Does::Nothing,
            false => Does::Changed,
        }
    }

    pub fn other(&mut self) -> Does {
        self.shows_all = !self.shows_all;
        self.moves_to(0);
        Does::Changed
    }

    /// A press on a row: it is marked, or the only one that is chosen, and a second one soon opens it.
    pub fn presses(&mut self, row: usize, now: Instant) -> Does {
        const TWICE: Duration = Duration::from_millis(500);
        let was = self.pressed.replace((row, now));
        self.at = row;
        if was.is_some_and(|(of, at)| of == row && now.duration_since(at) < TWICE) {
            self.pressed = None;
            return self.opens(row);
        }
        self.marks(row);
        Does::Changed
    }

    fn marks(&mut self, row: usize) {
        let entry = self.entry(row).filter(|_| self.is_several);
        if let Some(entry) = entry.map(|at| &mut self.all[at]) {
            entry.is_on = !entry.is_on && !entry.is_dir;
        }
    }

    fn opens(&mut self, row: usize) -> Does {
        let Some(entry) = self.entry(row) else {
            if let Some(above) = self.dir.parent().filter(|_| row == 0) {
                self.goes_to(above.to_owned());
                return Does::Changed;
            }
            return Does::Nothing;
        };
        let entry = &self.all[entry];
        match entry.is_dir {
            true => {
                self.goes_to(entry.path.clone());
                Does::Changed
            }
            false => Does::Chose(vec![entry.path.clone()]),
        }
    }

    /// Enter, or a press on the button: what is written where that is a path, or else those that are marked, or the one that the keys are at.
    pub fn takes(&mut self) -> Does {
        let written = &self.written.text;
        if written.contains(is_separator) {
            let home = written.strip_prefix('~').zip(home());
            let path = match home {
                Some((rest, home)) => home.join(rest.trim_start_matches(is_separator)),
                None => self.dir.join(written),
            };
            // The person wrote it, so it is looked at at once.
            return match std::fs::metadata(&path) {
                Ok(of) if of.is_dir() => {
                    self.goes_to(path);
                    Does::Changed
                }
                Ok(_) => Does::Chose(vec![path]),
                Err(why) => {
                    self.fault = Some(format!("{}: {why}", path.display()));
                    Does::Changed
                }
            };
        }
        let marked = self.all.iter().filter(|entry| entry.is_on);
        let marked: Vec<PathBuf> = marked.map(|entry| entry.path.clone()).collect();
        match marked.is_empty() {
            true => self.opens(self.at),
            false => Does::Chose(marked),
        }
    }

    /// What the pointer does in its field.
    pub fn points(&mut self, points: Points) -> Does {
        self.written.points(points);
        Does::Changed
    }

    pub fn key(&mut self, key: &Key) -> Does {
        let last = self.count().saturating_sub(1);
        let row = match &key.key[..] {
            "ArrowUp" if key.modifiers.alt || key.modifiers.meta => return self.opens(0),
            "ArrowDown" => self.at + 1,
            "ArrowUp" => self.at.saturating_sub(1),
            "PageDown" => self.at + PAGE,
            "PageUp" => self.at.saturating_sub(PAGE),
            "Home" if key.modifiers.control => 0,
            "End" if key.modifiers.control => last,
            " " if self.is_several && self.written.text.is_empty() => {
                self.marks(self.at);
                return Does::Changed;
            }
            "Backspace" if self.written.text.is_empty() && self.has_above() => {
                return self.opens(0);
            }
            _ => {
                self.written.key(key);
                // The first that has it, and not what leads up.
                let is_none = self.written.text.is_empty() || self.rows().is_empty();
                let first = usize::from(self.has_above() && !is_none);
                self.first = 0;
                self.moves_to(first);
                return Does::Changed;
            }
        };
        self.moves_to(row);
        Does::Changed
    }
}

fn home() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let home = std::env::var_os(name).filter(|home| !home.is_empty());
    home.map(PathBuf::from)
}

/// Where the first one of a session begins.
pub fn begins() -> PathBuf {
    let home = home().filter(|home| home.is_dir());
    home.unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")))
}

/// What is in a directory: the directories first, each by their names.
fn entries(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut all = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        // What a link leads to. One that leads nowhere is nothing to choose.
        let Ok(of) = std::fs::metadata(&path) else {
            continue;
        };
        if !of.is_dir() && !of.is_file() {
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        all.push(Entry {
            name: name.into_owned(),
            is_dir: of.is_dir(),
            bytes: of.len(),
            is_on: false,
            path,
        });
    }
    all.sort_by_cached_key(|entry| (!entry.is_dir, entry.name.to_lowercase()));
    Ok(all)
}

/// A piece of what a page is given.
pub enum Piece {
    File {
        name: String,
        kind: &'static str,
        /// In milliseconds since 1970.
        modified: u64,
    },
    Bytes(Vec<u8>),
}

/// What files are for: the page asked for them under this number, or the person let them go over it.
pub enum For {
    Asked(u32),
    Falls(Box<solving::Given>),
}

/// Files that are on their way to a page.
pub struct Giving {
    pub root: Root,
    /// Until the page has them.
    pub of: Option<For>,
    pub pieces: Receiver<Piece>,
}

/// Has a thread read the files. One that cannot be read any more is left out, as Chrome has it once a page reads it.
pub fn gives((root, of): (Root, For), files: Vec<PathBuf>, session: Waker) -> Giving {
    let (says, pieces) = sync_channel(WAITING);
    let thread = std::thread::Builder::new().name("files".to_owned());
    let thread = thread.spawn(move || {
        for path in files {
            if let Err(why) = reads(&path, &says, &session) {
                eprintln!("[host] a chosen file was not read: {why}");
            }
        }
        // The end is that nothing says anything more.
        drop(says);
        session.wake();
    });
    thread.expect("the OS refused a thread for files");
    Giving {
        root,
        of: Some(of),
        pieces,
    }
}

fn reads(path: &Path, says: &SyncSender<Piece>, session: &Waker) -> io::Result<()> {
    let mut file = File::open(path)?;
    let of = file.metadata()?;
    let modified = of.modified()?.duration_since(UNIX_EPOCH);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let say = |piece| {
        let is_heard = says.send(piece).is_ok();
        session.wake();
        is_heard
    };
    let mut goes_on = say(Piece::File {
        kind: kind_of(&name),
        name: name.into_owned(),
        modified: modified.map_or(0, |of| of.as_millis() as u64),
    });
    while goes_on {
        let mut bytes = vec![0; PIECE];
        let count = file.read(&mut bytes)?;
        if count == 0 {
            break;
        }
        bytes.truncate(count);
        goes_on = say(Piece::Bytes(bytes));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_says_which_files_it_wants() {
        let of = Accept::of("image/*, .TXT,application/pdf , .,x");
        let takes = ["a.png", "a.b.txt", "a.PDF", "txt", "a.mp4", "a"].map(|name| of.takes(name));
        assert_eq!(takes, [true, true, true, false, false, false]);
        assert!(Accept::of("").takes("a.mp4"));
    }

    #[test]
    fn a_directory_has_its_directories_first() {
        let dir = std::env::temp_dir().join(format!("chooser-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Zoo")).expect("a directory");
        for name in ["b.txt", "A.txt", ".c"] {
            std::fs::write(dir.join(name), name).expect("a file");
        }
        let all = entries(&dir).expect("it is there");
        let names: Vec<&str> = all.iter().map(|entry| &entry.name[..]).collect();
        std::fs::remove_dir_all(&dir).expect("it is there");
        assert_eq!(names, ["Zoo", ".c", "A.txt", "b.txt"]);
        assert_eq!(all[2].bytes, 5);
    }
}
