//! region.rs on Windows: a section that the paging file backs, whose size nothing changes, as Chromium's
//! base::subtle::PlatformSharedMemoryRegion makes one. The program inherits a handle that maps no executable view, as its standard output.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE, SetStdHandle};
use windows_sys::Win32::System::Memory::{
    FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_BASIC_INFORMATION, MEMORY_MAPPED_VIEW_ADDRESS,
    MapViewOfFile, UnmapViewOfFile, VirtualQuery,
};

use super::last_error;
use super::read_only::{ReadOnly, given, section};
use super::socket::{Attached, Inbox};
use crate::region::Region;

/// What the program's handle may do.
pub(super) const ACCESS: u32 = FILE_MAP_READ | FILE_MAP_WRITE;

pub(crate) struct Shared {
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    /// The zone's, for the process that is to have it too.
    section: Option<OwnedHandle>,
}

fn mapped(section: &OwnedHandle) -> MEMORY_MAPPED_VIEW_ADDRESS {
    let section = section.as_raw_handle() as HANDLE;
    // SAFETY: a new view of the whole section, at an address that the system chooses.
    let view = unsafe { MapViewOfFile(section, ACCESS, 0, 0, 0) };
    assert!(
        !view.Value.is_null(),
        "MapViewOfFile of a region failed: {}",
        last_error()
    );
    view
}

impl Shared {
    pub(crate) fn new(len: usize) -> Shared {
        let section = section(len as u64);
        let section = section.unwrap_or_else(|e| panic!("no memory for a region: {e}"));
        Shared {
            view: mapped(&section),
            section: Some(section),
        }
    }

    /// One with a handle for reading alone beside it.
    pub(crate) fn lent(len: usize) -> (Shared, ReadOnly) {
        let shared = Shared::new(len);
        let section = shared.section.as_ref().expect("just made");
        let reads = ReadOnly::of_section(section);
        let reads = reads.unwrap_or_else(|e| panic!("a region cannot be read: {e}"));
        (shared, reads)
    }

    pub(crate) fn start(&self) -> *mut core::ffi::c_void {
        self.view.Value
    }

    pub(super) fn section(&self) -> HANDLE {
        let section = self.section.as_ref();
        section
            .expect("the zone's side has the section")
            .as_raw_handle() as HANDLE
    }

    pub(crate) fn hand_off(&self, target: u32) -> std::io::Result<(Vec<u8>, Attached)> {
        let section = self.section.as_ref();
        given(
            section.expect("the zone's side has the section"),
            target,
            ACCESS,
        )
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: the view that `mapped` made, to which no reference is left.
        let r = unsafe { UnmapViewOfFile(self.view) };
        debug_assert_ne!(r, 0, "a view is unmapped as it was made");
    }
}

/// The region that the spawner placed, mapped, with its handle closed; none where it placed none.
pub(crate) fn take() -> Option<Region> {
    // SAFETY: reading a standard handle slot.
    let h = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: as above; the slot no longer names the section this function takes.
    let cleared = unsafe { SetStdHandle(STD_OUTPUT_HANDLE, std::ptr::null_mut()) };
    assert!(cleared != 0, "clearing standard output failed");
    // SAFETY: the inherited handle, whose one owner this is.
    Some(whole(&unsafe { OwnedHandle::from_raw_handle(h) }))
}

pub(crate) fn handed(_: &mut Inbox, bytes: &[u8], _: usize) -> Region {
    whole(&super::read_only::handed(bytes))
}

/// All of the region, whose handle is closed.
fn whole(section: &OwnedHandle) -> Region {
    let view = mapped(section);
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: an address of this process and a writable struct of its size.
    let written =
        unsafe { VirtualQuery(view.Value, &mut info, size_of::<MEMORY_BASIC_INFORMATION>()) };
    assert!(
        written != 0,
        "VirtualQuery of a region failed: {}",
        last_error()
    );
    let section = None;
    // A whole number of pages, which the spawner's own number may be less than.
    Region::of(Shared { view, section }, info.RegionSize)
}
