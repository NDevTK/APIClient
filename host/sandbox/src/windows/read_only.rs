//! read_only.rs on Windows: a section that the paging file backs. The zone writes it through a view of its own that is gone before anybody else has
//! the section, and gives each process a handle that maps it for reading alone, whose value goes in the frame.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{DuplicateHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MapViewOfFile, PAGE_READWRITE,
    UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, PROCESS_DUP_HANDLE};

use super::last_error;
use super::socket::{Attached, Inbox};

/// A handle of the section with FILE_MAP_READ.
pub(crate) struct ReadOnly(OwnedHandle);

/// A copy of `section` in the process `to` for reading alone.
fn for_reading(section: &OwnedHandle, to: HANDLE) -> std::io::Result<HANDLE> {
    let mut copy = std::ptr::null_mut();
    // SAFETY: live handles and a writable one.
    let ok = unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            section.as_raw_handle() as HANDLE,
            to,
            &mut copy,
            FILE_MAP_READ,
            0,
            0,
        )
    };
    if ok == 0 { Err(last_error()) } else { Ok(copy) }
}

impl ReadOnly {
    pub(crate) fn of(bytes: &[u8]) -> std::io::Result<ReadOnly> {
        let len = bytes.len() as u64;
        // SAFETY: a section without a name and with default security, which grants the creating user alone.
        let section = unsafe {
            CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                std::ptr::null(),
                PAGE_READWRITE,
                (len >> 32) as u32,
                len as u32,
                std::ptr::null(),
            )
        };
        if section.is_null() {
            return Err(last_error());
        }
        // SAFETY: a new handle, whose one owner this is.
        let section = unsafe { OwnedHandle::from_raw_handle(section) };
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
        // SAFETY: a new handle of this process, whose one owner this is.
        let own =
            unsafe { OwnedHandle::from_raw_handle(for_reading(&section, GetCurrentProcess())?) };
        Ok(ReadOnly(own))
    }

    pub(crate) fn hand_off(&self, target: u32) -> std::io::Result<(Vec<u8>, Attached)> {
        // SAFETY: opens a process by its number, which the zone started and has not reaped.
        let process = unsafe { OpenProcess(PROCESS_DUP_HANDLE, 0, target) };
        if process.is_null() {
            return Err(last_error());
        }
        // SAFETY: a new handle, whose one owner this is.
        let process = unsafe { OwnedHandle::from_raw_handle(process) };
        let copy = for_reading(&self.0, process.as_raw_handle() as HANDLE)?;
        Ok(((copy as u64).to_le_bytes().to_vec(), Attached))
    }
}

pub(crate) fn map_read_only(_: &mut Inbox, bytes: &[u8], len: usize) -> *const core::ffi::c_void {
    let value = bytes.try_into().map(u64::from_le_bytes);
    let value = value.expect("memory handed to a Windows process carries its handle");
    // SAFETY: the zone put the handle into this process for this one owner.
    let section = unsafe { OwnedHandle::from_raw_handle(value as usize as _) };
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
