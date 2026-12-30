//! The Windows arms of crate::platform.

use std::os::windows::io::IntoRawHandle;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Security::Cryptography::ProcessPrng;
use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_UNKNOWN, GetFileType};
use windows_sys::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, FreeConsole, GetStdHandle, STD_ERROR_HANDLE,
    STD_OUTPUT_HANDLE, SetStdHandle,
};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};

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

pub(crate) fn goes_first() {
    // SAFETY: it is this thread, and nothing else is touched.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL) };
}

/// bcryptprimitives!ProcessPrng, which Chromium's base/rand_util_win.cc reads: the process's per-CPU RNG,
/// which needs no handle and is documented never to fail.
pub(crate) fn fill_random(out: &mut [u8]) {
    // SAFETY: `out` is a live, writable buffer of its length.
    let ok = unsafe { ProcessPrng(out.as_mut_ptr(), out.len()) };
    assert!(ok != 0, "ProcessPrng failed");
}

/// `ucal_getDefaultTimeZone` of the ICU that Windows has since version 1703, which finds the name for the system's setting.
pub(crate) fn time_zone() -> Option<String> {
    use windows_sys::Win32::Globalization::ucal_getDefaultTimeZone;
    let (mut name, mut error) = ([0u16; 128], 0);
    let room = i32::try_from(name.len()).expect("it is short");
    // SAFETY: `name` is writable for the units that `room` says, and `error` is a live local.
    let count = unsafe { ucal_getDefaultTimeZone(name.as_mut_ptr(), room, &mut error) };
    // An error is greater than zero, and a warning, as of a name that fills the room, is less.
    let count = usize::try_from(count).ok().filter(|_| error <= 0)?;
    String::from_utf16(name.get(..count)?).ok()
}

/// The known folder of that name, wherever the person has put it.
pub(crate) fn downloads() -> Option<std::path::PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::UI::Shell::FOLDERID_Downloads;
    use windows_sys::core::{GUID, HRESULT};

    use super::SystemModule;

    let (shell, com) = (
        SystemModule::load("shell32.dll"),
        SystemModule::load("ole32.dll"),
    );
    type Known = unsafe extern "system" fn(*const GUID, u32, HANDLE, *mut *mut u16) -> HRESULT;
    type Free = unsafe extern "system" fn(*const core::ffi::c_void);
    // SAFETY: the exports' signatures (shlobj_core.h, combaseapi.h).
    let (known, free): (Known, Free) = unsafe {
        (
            shell.export(b"SHGetKnownFolderPath\0"),
            com.export(b"CoTaskMemFree\0"),
        )
    };
    let mut name: *mut u16 = std::ptr::null_mut();
    // SAFETY: a known folder's id, the user of the process, and a live local for the name.
    let result = unsafe { known(&FOLDERID_Downloads, 0, std::ptr::null_mut(), &mut name) };
    let path = (result >= 0 && !name.is_null()).then(|| {
        // SAFETY: the name that was given ends with a zero.
        let units = unsafe {
            let count = (0..).take_while(|&at| *name.add(at) != 0).count();
            std::slice::from_raw_parts(name, count)
        };
        std::ffi::OsString::from_wide(units).into()
    });
    // SAFETY: it is the caller's to free, whether it succeeded or not, and a null one is none.
    unsafe { free(name.cast()) };
    path
}

/// The machine's memory in bytes.
pub(crate) fn machine_memory() -> u64 {
    memory_status().ullTotalPhys
}

/// GetDiskFreeSpaceExW of a directory: what this user may have of the disk in all, and what of that is free.
pub(crate) fn disk(dir: &std::path::Path) -> std::io::Result<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let dir: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
    let (mut free, mut all) = (0, 0);
    // SAFETY: a path that ends with a zero, two numbers that the call writes, and none for the third.
    let ok =
        unsafe { GetDiskFreeSpaceExW(dir.as_ptr(), &mut free, &mut all, std::ptr::null_mut()) };
    match ok {
        0 => Err(std::io::Error::last_os_error()),
        _ => Ok((all, free)),
    }
}

/// The least of the physical memory and the commit limit's room still available.
pub(crate) fn commit_room() -> u64 {
    let m = memory_status();
    m.ullAvailPhys.min(m.ullAvailPageFile)
}

fn memory_status() -> windows_sys::Win32::System::SystemInformation::MEMORYSTATUSEX {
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
    m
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
/// The two handles that a program says something by.
const SAYS: [u32; 2] = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];

/// Whether something hears what is written there. A program with windows that Explorer starts finds no handle, or one that is no file.
fn hears(of: u32) -> bool {
    // SAFETY: a query of this process's own handle, or of what is none.
    unsafe { GetFileType(GetStdHandle(of)) != FILE_TYPE_UNKNOWN }
}

pub(crate) fn is_heard() -> bool {
    hears(STD_ERROR_HANDLE)
}

fn says_by(of: u32, handle: HANDLE) {
    // SAFETY: a handle that stays open as long as this process, or none.
    let ok = unsafe { SetStdHandle(of, handle) };
    debug_assert!(
        ok != 0,
        "SetStdHandle takes any handle: {}",
        super::last_error()
    );
}

/// base::RouteStdioToConsole (base/process/launch_win.cc): the console of the parent, for what goes nowhere.
pub(crate) fn meets_console() -> bool {
    let unheard = || SAYS.into_iter().filter(|of| !hears(*of));
    if unheard().next().is_none() {
        return false;
    }
    // SAFETY: attaches to the parent's console, where that has one and this process none.
    let is_there = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } != 0;
    let console = is_there.then(|| {
        std::fs::File::options()
            .read(true)
            .write(true)
            .open("CONOUT$")
    });
    let console = console
        .and_then(Result::ok)
        .map(IntoRawHandle::into_raw_handle);
    for of in unheard() {
        says_by(of, console.unwrap_or(std::ptr::null_mut()));
    }
    is_there
}

pub(crate) fn leaves_console() {
    // SAFETY: no arguments.
    unsafe { FreeConsole() };
    for of in SAYS {
        if !hears(of) {
            says_by(of, std::ptr::null_mut());
        }
    }
}

pub(crate) fn says_to(file: std::fs::File) -> std::io::Result<()> {
    let handle = file.into_raw_handle();
    SAYS.into_iter().for_each(|of| says_by(of, handle));
    Ok(())
}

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

/// Whether these pages are left out of what Windows Error Reporting has of this process as it crashes.
pub(crate) fn leaves_out(pages: *mut core::ffi::c_void, length: usize, is_out: bool) {
    use windows_sys::Win32::System::ErrorReporting::{
        WerRegisterExcludedMemoryBlock, WerUnregisterExcludedMemoryBlock,
    };
    // SAFETY: neither call reads or writes there. Where the block cannot be registered it is in the report.
    unsafe {
        match is_out {
            true => WerRegisterExcludedMemoryBlock(pages, length as u32),
            false => WerUnregisterExcludedMemoryBlock(pages),
        };
    }
}
