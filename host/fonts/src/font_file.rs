//! A font file as the zone has it open. The zone moves its bytes and reads none of them.

use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::path::Path;

/// What tells one writing of a file from the next: its size, the time of the last change to its bytes in two numbers, and what else the
/// system says in two more: on Unix the time of the last change to the file itself, on Windows that of its creation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp(pub [u64; 5]);

impl Stamp {
    #[cfg(unix)]
    pub fn of(m: &Metadata) -> Stamp {
        use std::os::unix::fs::MetadataExt;
        let times = [m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec()];
        let [a, b, c, d] = times.map(|t| t as u64);
        Stamp([m.len(), a, b, c, d])
    }

    #[cfg(windows)]
    pub fn of(m: &Metadata) -> Stamp {
        use std::os::windows::fs::MetadataExt;
        Stamp([m.len(), m.last_write_time(), 0, m.creation_time(), 0])
    }

    pub fn size(&self) -> u64 {
        self.0[0]
    }
}

pub struct FontFile {
    file: File,
    /// As it was opened.
    pub stamp: Stamp,
}

impl FontFile {
    /// Opens the file at `path`, where it is a regular one: another kind could leave the zone waiting for it.
    pub fn open(path: &Path) -> io::Result<FontFile> {
        let mut options = OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::custom_flags(
            &mut options,
            libc::O_NONBLOCK | libc::O_NOCTTY,
        );
        let file = options.open(path)?;
        let m = file.metadata()?;
        if !m.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let stamp = Stamp::of(&m);
        Ok(FontFile { file, stamp })
    }

    /// Fills `b` from `at`; false where that is not all in the file as it was opened, or it has changed since.
    pub fn read(&self, at: u64, b: &mut [u8]) -> bool {
        let end = at.checked_add(b.len() as u64);
        end.is_some_and(|end| end <= self.stamp.size())
            && self.fill(at, b).is_ok()
            && self.is_as_it_was()
    }

    /// Whether nothing was written to it since it was opened. It may have been moved or removed.
    pub fn is_as_it_was(&self) -> bool {
        let now = self.file.metadata().map(|m| Stamp::of(&m));
        now.is_ok_and(|now| now.0[..3] == self.stamp.0[..3])
    }

    #[cfg(unix)]
    fn fill(&self, at: u64, b: &mut [u8]) -> io::Result<()> {
        std::os::unix::fs::FileExt::read_exact_at(&self.file, b, at)
    }

    #[cfg(windows)]
    fn fill(&self, mut at: u64, mut b: &mut [u8]) -> io::Result<()> {
        while !b.is_empty() {
            match std::os::windows::fs::FileExt::seek_read(&self.file, b, at)? {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                n => {
                    at += n as u64;
                    b = &mut b[n..];
                }
            }
        }
        Ok(())
    }
}
