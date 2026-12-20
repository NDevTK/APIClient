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
unsafe extern "system" fn on_stop(event: u32) -> windows_sys::core::BOOL {
    use windows_sys::Win32::System::Console::{
        CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    };
    if matches!(
        event,
        CTRL_CLOSE_EVENT | CTRL_LOGOFF_EVENT | CTRL_SHUTDOWN_EVENT
    ) {
        crate::platform::SESSION_END.store(true, std::sync::atomic::Ordering::Relaxed);
    } else {
        crate::platform::CLOSE_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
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

/// A console control event counts a close request (Ctrl+C, break) or ends the session (close, logoff, shutdown) and
/// wakes every pump, on the console's own thread.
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
pub(crate) fn raise_close_request() {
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

/// A file under a fresh random name, opened unshared with FILE_FLAG_DELETE_ON_CLOSE, so the system deletes it
/// when its last handle closes, which it does for a terminated process too; marked sparse, so release_range can
/// free its blocks.
pub(crate) fn anonymous_file(dir: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_TEMPORARY, FILE_FLAG_DELETE_ON_CLOSE,
    };
    let mut r = [0u8; 16];
    fill_random(&mut r);
    let hex: String = r.iter().map(|x| format!("{x:02x}")).collect();
    let f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .attributes(FILE_ATTRIBUTE_TEMPORARY)
        .open(dir.join(format!("apiclient-spill-{hex}")))?;
    fs_control::<()>(
        &f,
        windows_sys::Win32::System::Ioctl::FSCTL_SET_SPARSE,
        None,
    )?;
    Ok(f)
}

/// FSCTL_SET_ZERO_DATA over a sparse file, which deallocates the whole clusters under the range.
pub(crate) fn release_range(file: &std::fs::File, off: u64, len: u64) -> std::io::Result<()> {
    use windows_sys::Win32::System::Ioctl::{FILE_ZERO_DATA_INFORMATION, FSCTL_SET_ZERO_DATA};
    let z = FILE_ZERO_DATA_INFORMATION {
        FileOffset: i64::try_from(off).expect("a spill offset fits i64"),
        BeyondFinalZero: i64::try_from(off + len).expect("a spill extent's end fits i64"),
    };
    fs_control(file, FSCTL_SET_ZERO_DATA, Some(&z))
}

/// DeviceIoControl of `code` on `file`, with `input` as its input buffer and no output.
fn fs_control<T>(file: &std::fs::File, code: u32, input: Option<&T>) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    let (p, n) = match input {
        Some(t) => (
            std::ptr::from_ref(t).cast::<core::ffi::c_void>(),
            size_of::<T>() as u32,
        ),
        None => (std::ptr::null(), 0),
    };
    let mut got = 0u32;
    // SAFETY: a handle `file` owns, an input buffer of `n` live bytes or none, no output buffer, and a writable
    // count; the call is synchronous, the handle not being overlapped.
    let ok = unsafe {
        windows_sys::Win32::System::IO::DeviceIoControl(
            file.as_raw_handle(),
            code,
            p,
            n,
            std::ptr::null_mut(),
            0,
            &mut got,
            std::ptr::null_mut(),
        )
    };
    if ok != 0 {
        Ok(())
    } else {
        Err(super::last_error())
    }
}
