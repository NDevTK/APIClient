//! The Windows arms of crate::platform.

use windows_sys::Win32::Security::Cryptography::ProcessPrng;
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// QueryPerformanceCounter, the monotonic clock, in nanoseconds since boot.
pub(crate) fn monotonic_ns() -> u64 {
    let (mut count, mut freq) = (0i64, 0i64);
    // SAFETY: both pointers name live locals; neither call fails on Windows XP or later.
    let ok = unsafe {
        QueryPerformanceCounter(&mut count) != 0 && QueryPerformanceFrequency(&mut freq) != 0
    };
    assert!(
        ok && freq > 0 && count >= 0,
        "the performance counter failed"
    );
    u64::try_from(count as u128 * 1_000_000_000 / freq as u128)
        .expect("the monotonic clock's nanoseconds fit a u64")
}

/// bcryptprimitives!ProcessPrng, which Chromium's base/rand_util_win.cc reads: the process's per-CPU RNG,
/// which needs no handle and is documented never to fail.
pub(crate) fn fill_random(out: &mut [u8]) {
    // SAFETY: `out` is a live, writable buffer of its length.
    let ok = unsafe { ProcessPrng(out.as_mut_ptr(), out.len()) };
    assert!(ok != 0, "ProcessPrng failed");
}

/// engine/obj_store.mjs's token for a system without /proc: `<pid>@pid`.
pub(crate) fn owner_token() -> String {
    format!("{}@pid", std::process::id())
}

/// SetFileTime through a handle opened for FILE_WRITE_ATTRIBUTES alone, with FILE_FLAG_BACKUP_SEMANTICS so a
/// directory opens too.
pub(crate) fn touch(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_ATTRIBUTES,
    };
    std::fs::OpenOptions::new()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?
        .set_modified(std::time::SystemTime::now())
}

/// GlobalMemoryStatusEx: the least of the physical memory and the commit limit's room still available.
pub(crate) fn commit_room() -> u64 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: a live MEMORYSTATUSEX whose length field is set.
    let ok = unsafe { GlobalMemoryStatusEx(&mut m) };
    assert!(
        ok != 0,
        "GlobalMemoryStatusEx failed: {}",
        std::io::Error::last_os_error()
    );
    m.ullAvailPhys.min(m.ullAvailPageFile)
}

unsafe extern "system" fn on_stop(_: u32) -> windows_sys::core::BOOL {
    crate::platform::STOP.store(true, std::sync::atomic::Ordering::Relaxed);
    1
}

/// A console control event (Ctrl+C, break, close) sets the stop request, on the console's own thread.
pub(crate) fn arm_stop_request() {
    // SAFETY: a handler of the documented signature, which lives for the process.
    let ok =
        unsafe { windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(on_stop), 1) };
    assert!(
        ok != 0,
        "SetConsoleCtrlHandler failed: {}",
        std::io::Error::last_os_error()
    );
}

/// GetDiskFreeSpaceExW: the bytes available to this process's user on the volume holding `path`.
pub(crate) fn disk_room(path: &std::path::Path) -> u64 {
    let w = super::wide(path.as_os_str());
    let mut avail = 0u64;
    // SAFETY: a NUL-terminated path and a writable count; the other outputs are not asked for.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            w.as_ptr(),
            &mut avail,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert!(
        ok != 0,
        "GetDiskFreeSpaceExW of {} failed: {}",
        path.display(),
        std::io::Error::last_os_error()
    );
    avail
}
