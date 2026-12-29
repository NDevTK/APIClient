//! read_only.rs on Linux and macOS: an object without a name whose one descriptor lets nobody write (`backend::frozen_memory`).

use std::os::fd::{AsRawFd, OwnedFd};

use crate::backend::frozen_memory;
use crate::unix_socket::{Attached, Inbox};

pub(crate) struct ReadOnly(OwnedFd);

impl ReadOnly {
    pub(crate) fn of(bytes: &[u8]) -> std::io::Result<ReadOnly> {
        frozen_memory(bytes).map(ReadOnly)
    }

    pub(crate) fn hand_off(&self, _target: u32) -> std::io::Result<(Vec<u8>, Attached)> {
        Ok((Vec::new(), Some(self.0.try_clone()?)))
    }
}

pub(crate) fn map_read_only(inbox: &mut Inbox, bytes: &[u8], len: usize) -> *const libc::c_void {
    let object = inbox.take(bytes);
    // SAFETY: a new mapping, at an address that the system chooses, of a descriptor that this process has.
    let start = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ,
            libc::MAP_SHARED,
            object.as_raw_fd(),
            0,
        )
    };
    assert!(
        start != libc::MAP_FAILED,
        "mapping {len} bytes that the zone handed failed: {}",
        std::io::Error::last_os_error()
    );
    start
}
