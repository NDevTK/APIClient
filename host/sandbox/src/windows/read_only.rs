//! read_only.rs on Windows: a section that the paging file backs. The zone writes it through a view of its own that is gone before anybody else has
//! the section, and gives each process a handle that maps it for reading alone, whose value goes in the frame, and of which none that may more is made.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{DuplicateHandle, HANDLE, INVALID_HANDLE_VALUE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile,
    PAGE_READWRITE, UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE};

use super::last_error;
use super::socket::{Attached, Inbox};

/// A handle of the section with FILE_MAP_READ.
pub(crate) struct ReadOnly(OwnedHandle);

/// A copy of `section` in the process `to`, which may do this with it.
fn copied(section: &OwnedHandle, to: HANDLE, access: u32) -> std::io::Result<HANDLE> {
    let mut copy = std::ptr::null_mut();
    // SAFETY: live handles and a writable one.
    let ok = unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            section.as_raw_handle() as HANDLE,
            to,
            &mut copy,
            access,
            0,
            0,
        )
    };
    if ok == 0 { Err(last_error()) } else { Ok(copy) }
}

/// The section for the process of this number, by a handle whose value goes in the frame.
pub(super) fn given(
    section: &OwnedHandle,
    target: u32,
    access: u32,
) -> std::io::Result<(Vec<u8>, Attached)> {
    // SAFETY: opens a process by its number, which the zone started and has not reaped.
    let process = unsafe { OpenProcess(PROCESS_DUP_HANDLE, 0, target) };
    if process.is_null() {
        return Err(last_error());
    }
    // SAFETY: a new handle, whose one owner this is.
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    let copy = copied(section, process.as_raw_handle() as HANDLE, access)?;
    Ok(((copy as u64).to_le_bytes().to_vec(), Attached))
}

/// The handle that these bytes of a frame name.
pub(super) fn handed(bytes: &[u8]) -> OwnedHandle {
    let value = bytes.try_into().map(u64::from_le_bytes);
    let value = value.expect("memory handed to a Windows process carries its handle");
    // SAFETY: the zone put the handle into this process for this one owner.
    unsafe { OwnedHandle::from_raw_handle(value as usize as _) }
}

/// Nobody is given more of a section than its handle has: whoever has one for reading would make another of it that writes, since a section without a
/// name has no security where none is stated. Chromium states an empty list (base/memory/platform_shared_memory_region_win.cc), and this one
/// takes from the owner, whom the sandboxed process runs as, that they may change the list.
const NOBODY: &str = "D:P(A;;RC;;;OW)\0";

/// A section of so many bytes with that security.
pub(super) fn section(len: u64) -> std::io::Result<OwnedHandle> {
    let words: Vec<u16> = NOBODY.encode_utf16().collect();
    let mut security = std::ptr::null_mut();
    // SAFETY: a NUL-terminated string and a writable pointer.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            words.as_ptr(),
            SDDL_REVISION_1,
            &mut security,
            std::ptr::null_mut(),
        )
    };
    assert!(ok != 0, "the security of a section: {}", last_error());
    let of = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: security,
        bInheritHandle: 0,
    };
    // SAFETY: a section without a name, and a descriptor that lives until it is made.
    let section = unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            &of,
            PAGE_READWRITE,
            (len >> 32) as u32,
            len as u32,
            std::ptr::null(),
        )
    };
    let error = last_error();
    // SAFETY: what the call above allocated, once.
    unsafe { LocalFree(security) };
    if section.is_null() {
        return Err(error);
    }
    // SAFETY: a new handle, whose one owner this is.
    Ok(unsafe { OwnedHandle::from_raw_handle(section) })
}

impl ReadOnly {
    pub(crate) fn of(bytes: &[u8]) -> std::io::Result<ReadOnly> {
        let section = section(bytes.len() as u64)?;
        let raw = section.as_raw_handle() as HANDLE;
        // SAFETY: a new view of the whole section, which is as large as `bytes`, written before anybody else has it and then gone.
        unsafe {
            let view = MapViewOfFile(raw, FILE_MAP_WRITE, 0, 0, 0);
            if view.Value.is_null() {
                return Err(last_error());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), view.Value.cast(), bytes.len());
            let ok = UnmapViewOfFile(view);
            debug_assert_ne!(ok, 0, "a view is unmapped as it was made");
        }
        ReadOnly::of_section(&section)
    }

    pub(super) fn of_section(section: &OwnedHandle) -> std::io::Result<ReadOnly> {
        // SAFETY: a new handle of this process, whose one owner this is.
        Ok(ReadOnly(unsafe {
            OwnedHandle::from_raw_handle(copied(section, GetCurrentProcess(), FILE_MAP_READ)?)
        }))
    }

    pub(crate) fn hand_off(&self, target: u32) -> std::io::Result<(Vec<u8>, Attached)> {
        given(&self.0, target, FILE_MAP_READ)
    }
}

pub(crate) fn map_read_only(_: &mut Inbox, bytes: &[u8], len: usize) -> *const core::ffi::c_void {
    let section = handed(bytes);
    // SAFETY: a new view of so many bytes, at an address that the system chooses.
    let view =
        unsafe { MapViewOfFile(section.as_raw_handle() as HANDLE, FILE_MAP_READ, 0, 0, len) };
    assert!(
        !view.Value.is_null(),
        "mapping {len} bytes that the zone handed failed: {}",
        last_error()
    );
    view.Value
}

/// # Safety
/// `start` came of `map_read_only`, and nothing refers to what is there.
pub(crate) unsafe fn unmap_read_only(start: *const core::ffi::c_void, _: usize) {
    let view = MEMORY_MAPPED_VIEW_ADDRESS {
        Value: start.cast_mut(),
    };
    // SAFETY: the caller's word.
    let ok = unsafe { UnmapViewOfFile(view) };
    debug_assert_ne!(ok, 0, "a view is unmapped as it was made");
}
