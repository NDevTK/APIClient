//! region.rs on Linux and macOS: an object without a name, of which each side maps all.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

use crate::backend::{lent_memory, nameless_memory};
use crate::region::Region;
use crate::unix_read_only::ReadOnly;
use crate::unix_socket::{Attached, Inbox};

/// The descriptor that a sandboxed program's region sits at until it is mapped.
pub(crate) const REGION_FD: RawFd = 4;

pub(crate) struct Shared {
    start: *mut libc::c_void,
    len: usize,
    /// The zone's, for the process that is to have it too.
    object: Option<OwnedFd>,
}

fn mapped(object: &OwnedFd, len: usize) -> *mut libc::c_void {
    // SAFETY: a new mapping, at an address that the system chooses, of an object of this size.
    let start = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            object.as_raw_fd(),
            0,
        )
    };
    assert!(
        start != libc::MAP_FAILED,
        "mapping a region of {len} bytes failed: {}",
        std::io::Error::last_os_error()
    );
    start
}

impl Shared {
    pub(crate) fn new(len: usize) -> Shared {
        let object = nameless_memory(len);
        Shared {
            start: mapped(&object, len),
            len,
            object: Some(object),
        }
    }

    /// One with a descriptor for reading alone beside it.
    pub(crate) fn lent(len: usize) -> (Shared, ReadOnly) {
        let [object, reads] = lent_memory(len);
        let shared = Shared {
            start: mapped(&object, len),
            len,
            object: Some(object),
        };
        (shared, ReadOnly(reads))
    }

    pub(crate) fn start(&self) -> *mut libc::c_void {
        self.start
    }

    pub(crate) fn fd(&self) -> RawFd {
        let object = self.object.as_ref();
        object.expect("the zone's side has the object").as_raw_fd()
    }

    pub(crate) fn hand_off(&self, _target: u32) -> std::io::Result<(Vec<u8>, Attached)> {
        let object = self.object.as_ref();
        let object = object.expect("the zone's side has the object");
        Ok((Vec::new(), Some(object.try_clone()?)))
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: the mapping that `mapped` made, to which no reference is left.
        let r = unsafe { libc::munmap(self.start, self.len) };
        debug_assert_eq!(r, 0, "a mapping is unmapped as it was made");
    }
}

/// All of the region, whose descriptor is closed.
fn whole(object: &OwnedFd, len: usize) -> Region {
    let (start, object) = (mapped(object, len), None);
    Region::of(Shared { start, len, object }, len)
}

/// The region that the spawner placed, mapped, with its descriptor closed; none where it placed none.
pub(crate) fn take() -> Option<Region> {
    // SAFETY: an all-zero stat is a valid value of the C struct.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `st` is writable.
    if unsafe { libc::fstat(REGION_FD, &mut st) } != 0 {
        return None;
    }
    // SAFETY: the spawner placed it for this program, and this is its one owner.
    let object = unsafe { OwnedFd::from_raw_fd(REGION_FD) };
    let len = usize::try_from(st.st_size).expect("the size of a region");
    Some(whole(&object, len))
}

pub(crate) fn handed(inbox: &mut Inbox, bytes: &[u8], len: usize) -> Region {
    whole(&inbox.take(bytes), len)
}
