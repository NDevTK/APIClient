//! `crate::CodeFile` on Linux: a memfd sealed against writing, growing, shrinking and further seals, whose pages every program that
//! maps it shares. The program is handed it on descriptor 4 and refuses one without the seals.

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, RawFd};
use std::os::unix::fs::FileExt;
use std::path::Path;

/// The descriptor an engine program's code sits at.
pub(super) const CODE_FD: RawFd = 4;

const SEALS: libc::c_int =
    libc::F_SEAL_WRITE | libc::F_SEAL_GROW | libc::F_SEAL_SHRINK | libc::F_SEAL_SEAL;

pub(crate) struct CodeFile(File);

/// An empty memfd that takes seals and that execve(2) refuses, which Linux 6.3 has a flag for and a system may demand
/// (vm.memfd_noexec).
fn memfd() -> std::io::Result<File> {
    let make = |flags| {
        // SAFETY: a NUL-terminated name and flags.
        let fd = unsafe { libc::memfd_create(c"apiclient-code".as_ptr(), flags) };
        // SAFETY: a new descriptor this file owns.
        (fd >= 0).then(|| unsafe { File::from_raw_fd(fd) })
    };
    make(libc::MFD_CLOEXEC | libc::MFD_NOEXEC_SEAL)
        .or_else(|| make(libc::MFD_CLOEXEC | libc::MFD_ALLOW_SEALING))
        .ok_or_else(std::io::Error::last_os_error)
}

impl CodeFile {
    fn sealed(file: File) -> std::io::Result<CodeFile> {
        // SAFETY: an open descriptor and integer arguments.
        if unsafe { libc::fcntl(file.as_raw_fd(), libc::F_ADD_SEALS, SEALS) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        assert!(
            is_sealed(&file),
            "the kernel took a memfd's seals and does not state them"
        );
        Ok(CodeFile(file))
    }

    pub(crate) fn open(path: &Path) -> std::io::Result<CodeFile> {
        let mut file = memfd()?;
        std::io::copy(&mut File::open(path)?, &mut file)?;
        CodeFile::sealed(file)
    }

    pub(crate) fn of(bytes: &[u8]) -> std::io::Result<CodeFile> {
        let mut file = memfd()?;
        file.write_all(bytes)?;
        CodeFile::sealed(file)
    }

    pub(crate) fn read_at(&self, buf: &mut [u8], at: u64) -> std::io::Result<usize> {
        self.0.read_at(buf, at)
    }

    pub(crate) fn sent(&self) -> Vec<u8> {
        Vec::new()
    }

    pub(super) fn fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }
}

fn is_sealed(file: &File) -> bool {
    // SAFETY: an open descriptor and no argument.
    let has = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GET_SEALS) };
    has >= 0 && has & SEALS == SEALS
}

/// Whether the spawner placed a code file.
pub(super) fn is_placed() -> bool {
    // SAFETY: a descriptor number and no argument.
    unsafe { libc::fcntl(CODE_FD, libc::F_GETFD) >= 0 }
}

/// The code file the spawner placed, refused where a process could still write it. Called once.
pub(super) fn placed() -> File {
    // SAFETY: lockdown checked the descriptor is open and placed by the spawner; this is its one owner.
    let file = unsafe { File::from_raw_fd(CODE_FD) };
    assert!(
        is_sealed(&file),
        "the code file the spawner placed is not sealed: a process could write what this one runs"
    );
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_file_takes_no_write_and_a_plain_memfd_is_not_one() {
        let code = CodeFile::of(b"code").expect("a memfd");
        assert!(is_sealed(&code.0));
        assert!((&code.0).write_all(b"other").is_err());
        assert!(code.0.set_len(0).is_err());
        assert!(!is_sealed(&memfd().expect("a memfd")));
    }
}
