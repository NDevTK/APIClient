//! `crate::CodeFile` on Windows: the file held open with no sharing but for reading, so no process opens it to write or delete it.
//! The program is handed, as its standard output, a duplicate that reads and executes alone.

use std::fs::{File, OpenOptions};
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_FLAG_DELETE_ON_CLOSE, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_SHARE_READ,
    FILE_TYPE_DISK, GetFileType,
};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_OUTPUT_HANDLE, SetStdHandle};
use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_EXECUTE, FILE_MAP_READ, MapViewOfFile, PAGE_EXECUTE_READ,
    PAGE_READONLY, VirtualProtect,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// What the program may do with the file.
pub(super) const GRANTED: u32 = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;

pub(crate) struct CodeFile(File);

impl CodeFile {
    pub(crate) fn open(path: &Path) -> std::io::Result<CodeFile> {
        OpenOptions::new()
            .access_mode(GRANTED)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .map(CodeFile)
    }

    /// A temporary file, read back once no process can write it, that goes with its last handle.
    pub(crate) fn of(bytes: &[u8]) -> std::io::Result<CodeFile> {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let name = format!(
            "apiclient-code-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, bytes)?;
        let code = CodeFile(
            OpenOptions::new()
                .access_mode(GRANTED | DELETE)
                .share_mode(FILE_SHARE_READ)
                .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
                .open(&path)?,
        );
        let mut held = vec![0u8; bytes.len() + 1];
        let mut n = 0;
        while let more @ 1.. = code.read_at(&mut held[n..], n as u64)? {
            n += more;
        }
        if held[..n] != *bytes {
            return Err(std::io::Error::other(
                "another process wrote the code file before it was closed to writing",
            ));
        }
        Ok(code)
    }

    pub(crate) fn read_at(&self, buf: &mut [u8], at: u64) -> std::io::Result<usize> {
        self.0.seek_read(buf, at)
    }

    pub(crate) fn sent(&self) -> Vec<u8> {
        Vec::new()
    }

    pub(super) fn handle(&self) -> HANDLE {
        self.0.as_raw_handle()
    }
}

/// The code file the spawner placed as this process's standard output, where it placed one.
pub(super) fn placed() -> Option<File> {
    // SAFETY: reading a standard handle slot.
    let h = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    if h.is_null() || h == INVALID_HANDLE_VALUE {
        return None;
    }
    // SAFETY: the slot no longer names the file this function takes.
    let cleared = unsafe { SetStdHandle(STD_OUTPUT_HANDLE, std::ptr::null_mut()) };
    assert!(cleared != 0, "clearing standard output failed");
    // SAFETY: a handle query.
    let kind = unsafe { GetFileType(h) };
    assert!(
        kind == FILE_TYPE_DISK,
        "the code file's handle is of type {kind}"
    );
    // SAFETY: the inherited handle, whose one owner this is.
    Some(File::from(unsafe { OwnedHandle::from_raw_handle(h) }))
}

/// The whole of `code` mapped for the life of the process, to be read; its text runs after `make_code_executable`. No view of it is
/// ever writable, and the pages are those every program that maps it has.
pub fn map_code(code: File) -> std::io::Result<NonNull<[u8]>> {
    let len = usize::try_from(code.metadata()?.len()).map_err(std::io::Error::other)?;
    // SAFETY: an open file, no name and default security.
    let section = unsafe {
        CreateFileMappingW(
            code.as_raw_handle(),
            std::ptr::null(),
            PAGE_EXECUTE_READ,
            0,
            0,
            std::ptr::null(),
        )
    };
    if section.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: a new handle this function owns; the view keeps the section.
    let section = unsafe { OwnedHandle::from_raw_handle(section) };
    // SAFETY: a live section mapped whole where the system chooses.
    let view = unsafe {
        MapViewOfFile(
            section.as_raw_handle(),
            FILE_MAP_READ | FILE_MAP_EXECUTE,
            0,
            0,
            len,
        )
    };
    let at = NonNull::new(view.Value.cast::<u8>()).ok_or_else(std::io::Error::last_os_error)?;
    protect(at.as_ptr(), len, PAGE_READONLY)?;
    Ok(NonNull::slice_from_raw_parts(at, len))
}

fn protect(at: *const u8, len: usize, to: u32) -> std::io::Result<()> {
    let mut old = 0;
    // SAFETY: pages of this process, whose content no protection asked for here lets anyone write.
    match unsafe { VirtualProtect(at.cast(), len, to, &mut old) } {
        0 => Err(std::io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// `len` bytes of code at `at` run and are not written from now on.
pub fn make_code_executable(at: *const u8, len: usize) -> std::io::Result<()> {
    protect(at, len, PAGE_EXECUTE_READ)?;
    // SAFETY: a range of this process.
    match unsafe { FlushInstructionCache(GetCurrentProcess(), at.cast(), len) } {
        0 => Err(std::io::Error::last_os_error()),
        _ => Ok(()),
    }
}

/// They no longer run.
pub fn make_code_readable(at: *const u8, len: usize) -> std::io::Result<()> {
    protect(at, len, PAGE_READONLY)
}
