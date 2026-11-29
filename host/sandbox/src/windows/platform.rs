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

/// The completion ports of the process's pumps (pump.rs), as handle values, which the stop request wakes.
static STOP_PORTS: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn add_stop_port(port: usize) {
    STOP_PORTS
        .lock()
        .expect("the stop ports' lock is never poisoned")
        .push(port);
}

pub(crate) fn forget_stop_port(port: usize) {
    let mut ports = STOP_PORTS
        .lock()
        .expect("the stop ports' lock is never poisoned");
    let at = ports
        .iter()
        .position(|&p| p == port)
        .expect("a pump's port was added when it was made");
    ports.swap_remove(at);
}

/// The console runs this on a thread of its own, so it may take the lock a pump's drop holds while it closes.
unsafe extern "system" fn on_stop(_: u32) -> windows_sys::core::BOOL {
    crate::platform::STOP.store(true, std::sync::atomic::Ordering::Relaxed);
    for &port in STOP_PORTS
        .lock()
        .expect("the stop ports' lock is never poisoned")
        .iter()
    {
        // SAFETY: a port in the list is open; a pump removes it under this lock before closing it.
        let ok = unsafe {
            windows_sys::Win32::System::IO::PostQueuedCompletionStatus(
                port as windows_sys::Win32::Foundation::HANDLE,
                0,
                super::pump::STOP_KEY,
                std::ptr::null(),
            )
        };
        assert!(
            ok != 0,
            "PostQueuedCompletionStatus failed: {}",
            std::io::Error::last_os_error()
        );
    }
    1
}

/// A console control event (Ctrl+C, break, close) sets the stop request and wakes every pump, on the
/// console's own thread.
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

/// A console control event as the console delivers one: the handler, run on a thread of its own.
pub(crate) fn raise_stop_for_test() {
    std::thread::spawn(|| {
        // SAFETY: the handler of the documented signature, called as the console calls it.
        unsafe { on_stop(windows_sys::Win32::System::Console::CTRL_C_EVENT) };
    })
    .join()
    .expect("the console handler's thread ended");
}

/// No per-process commit limit is read: the sandbox's job object sets none.
/// Named residual. Not covered: a job object an outer launcher placed the process in with a ProcessMemoryLimit
/// (QueryInformationJobObject's JOBOBJECT_EXTENDED_LIMIT_INFORMATION). Next diff builds: that limit less the
/// process's PrivateUsage. Absence shows as: an instance's `ramLimitSource` reading `growth-refused` on a Windows
/// host started under such a job.
pub(crate) fn process_commit_room(_pid: u32) -> u64 {
    u64::MAX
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
