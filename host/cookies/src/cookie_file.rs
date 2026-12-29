//! The file of the cookies as the zone has it: sealed bytes behind one line that says of what form they are and who has the key. It is written over by
//! rename, so what a crash leaves is the old one or the new one.

use std::io::{Error, ErrorKind};
use std::path::PathBuf;

use apiclient_messages::cookies::FILE;
use apiclient_sandbox::os_crypt::Keeper;

const MAGIC: &str = "apiclient-cookies/1";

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

    pub fn write(&self, sealed: &[u8], keeper: Keeper) -> std::io::Result<()> {
        let new = self.path.with_extension("new");
        std::fs::write(&new, [line(keeper).as_bytes(), sealed].concat())?;
        std::fs::rename(&new, &self.path)
    }

    /// The file is another's from now on, and its place is free: what does not open is kept for who can open it.
    pub fn puts_aside(&self) -> std::io::Result<PathBuf> {
        let to = |count: u32| {
            let mut name = self.path.clone().into_os_string();
            name.push(format!(" (not opened {count})"));
            PathBuf::from(name)
        };
        let free = (1..100).map(to).find(|path| !path.exists());
        let to = free.ok_or_else(|| Error::other("too many stand there already"))?;
        std::fs::rename(&self.path, &to)?;
        Ok(to)
    }
}
