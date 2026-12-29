//! platform.rs's console on Linux and macOS, where every program has that of who started it, or nobody's.

use std::os::fd::AsRawFd;

pub(crate) fn meets_console() -> bool {
    false
}

pub(crate) fn leaves_console() {}

pub(crate) fn is_heard() -> bool {
    true
}

pub(crate) fn says_to(file: std::fs::File) -> std::io::Result<()> {
    for of in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        // SAFETY: descriptors of this process.
        if unsafe { libc::dup2(file.as_raw_fd(), of) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}
