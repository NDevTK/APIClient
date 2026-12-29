//! The file of the cookies as the zone has it: sealed bytes behind one line that says of what form they are and who has the key. It is written over by
//! rename, so what a crash or a loss of power leaves is the old one or the new one.

use std::io::{Error, ErrorKind};
use std::path::PathBuf;

use apiclient_messages::cookies::FILE;
use apiclient_sandbox::os_crypt::Keeper;
use apiclient_sandbox::platform::replaces;

const MAGIC: &str = "apiclient-cookies/1";

#[derive(Clone)]
pub struct CookieFile {
    path: PathBuf,
}

/// The file as it was read.
#[derive(Debug, PartialEq)]
pub enum Read {
    Nothing,
    /// The bytes, and who has their key.
    Sealed(Vec<u8>, Keeper),
    /// It is of no form that this version has.
    Other,
}

fn line(keeper: Keeper) -> String {
    let who = match keeper {
        Keeper::System => "system",
        Keeper::File => "file",
    };
    format!("{MAGIC} {who}\n")
}

impl CookieFile {
    pub fn at(path: PathBuf) -> CookieFile {
        CookieFile { path }
    }

    pub fn read(&self) -> std::io::Result<Read> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(why) if why.kind() == ErrorKind::NotFound => return Ok(Read::Nothing),
            Err(why) => return Err(why),
        };
        let of = [Keeper::System, Keeper::File].into_iter().find_map(|who| {
            let sealed = bytes.strip_prefix(line(who).as_bytes())?;
            (sealed.len() <= FILE).then(|| Read::Sealed(sealed.to_vec(), who))
        });
        Ok(of.unwrap_or(Read::Other))
    }

    /// It waits for the disk.
    pub fn write(&self, sealed: &[u8], keeper: Keeper) -> std::io::Result<()> {
        replaces(&self.path, &[line(keeper).as_bytes(), sealed].concat())
    }

    /// The place of the `count`th file that did not open.
    fn aside(&self, count: u32) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(format!(" (not opened {count})"));
        PathBuf::from(name)
    }

    fn asides(&self) -> impl Iterator<Item = PathBuf> {
        (1..100).map(|count| self.aside(count))
    }

    pub fn is_there(&self) -> bool {
        self.path.exists()
    }

    /// Whether one that did not open is there.
    pub fn has_asides(&self) -> bool {
        self.asides().any(|path| path.exists())
    }

    /// It goes, with those that did not open.
    pub fn goes(&self) -> std::io::Result<()> {
        let all = [self.path.clone(), self.path.with_extension("new")];
        for path in all.into_iter().chain(self.asides()) {
            match std::fs::remove_file(path) {
                Err(why) if why.kind() != ErrorKind::NotFound => return Err(why),
                _ => {}
            }
        }
        Ok(())
    }

    /// The file is another's from now on, and its place is free: what does not open is kept for who can open it.
    pub fn puts_aside(&self) -> std::io::Result<PathBuf> {
        let free = self.asides().find(|path| !path.exists());
        let to = free.ok_or_else(|| Error::other("too many stand there already"))?;
        std::fs::rename(&self.path, &to)?;
        Ok(to)
    }
}
