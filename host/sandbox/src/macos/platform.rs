//! The macOS arms of crate::platform.

pub(crate) use crate::unix_console::{is_heard, leaves_console, meets_console, says_to};
pub(crate) use crate::unix_time_zone::time_zone;

pub(crate) fn monotonic_ns() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid, writable timespec for the call's duration.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    assert!(
        rc == 0,
        "the monotonic clock failed: {}",
        std::io::Error::last_os_error()
    );
    (ts.tv_sec as u64) * 1_000_000_000 + ts.tv_nsec as u64
}

/// getentropy(2), which takes at most 256 bytes a call.
pub(crate) fn fill_random(out: &mut [u8]) {
    for chunk in out.chunks_mut(256) {
        // SAFETY: `chunk` is a valid, writable region of its length, at most 256 bytes.
        let rc = unsafe { libc::getentropy(chunk.as_mut_ptr().cast(), chunk.len()) };
        assert!(
            rc == 0,
            "the OS refused randomness: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// sysctlbyname(3) of a fixed-size integer `name`.
fn sysctl<T: Copy + Default>(name: &std::ffi::CStr) -> T {
    let mut v = T::default();
    let mut len = size_of::<T>();
    // SAFETY: a NUL-terminated name and a writable value of the size passed; no new value.
    let rc = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&mut v as *mut T).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    assert!(
        rc == 0 && len == size_of::<T>(),
        "sysctl {} failed or answered {len} bytes: {}",
        name.to_string_lossy(),
        std::io::Error::last_os_error()
    );
    v
}

/// The machine's memory in bytes.
pub(crate) fn machine_memory() -> u64 {
    sysctl(c"hw.memsize")
}

/// statvfs(3) of a directory: all blocks, and those that are free for who is not root.
pub(crate) fn disk(dir: &std::path::Path) -> std::io::Result<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;

    let dir = std::ffi::CString::new(dir.as_os_str().as_bytes())?;
    // SAFETY: a zeroed statvfs is one, the path ends with a zero, and the call writes the struct alone.
    let (rc, of) = unsafe {
        let mut of: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(dir.as_ptr(), &mut of), of)
    };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let block = of.f_frsize;
    Ok((
        u64::from(of.f_blocks) * block,
        u64::from(of.f_bavail) * block,
    ))
}

/// The bytes the system could still commit to this host's processes: the kernel's own available-memory figure,
/// kern.memorystatus_level, which XNU's vm_pressure_response (osfmk/vm/vm_pageout.c) sets to the memorystatus
/// available pages as a whole percentage of all pages, times hw.memsize. It is the macOS counterpart of Linux's
/// MemAvailable, read in steps of one percent.
pub(crate) fn commit_room() -> u64 {
    let level: u32 = sysctl(c"kern.memorystatus_level");
    assert!(
        level <= 100,
        "kern.memorystatus_level is a percentage and reads {level}"
    );
    machine_memory() / 100 * u64::from(level)
}

extern "C" fn on_stop(sig: libc::c_int) {
    if sig == libc::SIGTERM {
        crate::platform::SESSION_END.store(true, std::sync::atomic::Ordering::Relaxed);
    } else {
        crate::platform::CLOSE_REQUESTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// SIGTERM ends the session, SIGINT and SIGHUP count a close request; the handler writes one lock-free atomic, which
/// is async-signal-safe. Each pump's kqueue sees the same delivery (pump.rs), which wakes it.
pub(crate) fn arm_stop_request() {
    for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY: a zeroed sigaction with a handler of the C signature, no flags beyond SA_RESTART.
        let rc = unsafe {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = on_stop as *const () as libc::sighandler_t;
            sa.sa_flags = libc::SA_RESTART;
            libc::sigaction(sig, &sa, std::ptr::null_mut())
        };
        assert!(
            rc == 0,
            "sigaction failed: {}",
            std::io::Error::last_os_error()
        );
    }
}

/// The one at home, which every user of macOS has.
pub(crate) fn downloads() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME").filter(|home| !home.is_empty())?;
    Some(std::path::PathBuf::from(home).join("Downloads"))
}

/// SIGINT to this process, as a terminal's Ctrl+C sends it: a request to close the browser.
pub(crate) fn raise_close_request() {
    // SAFETY: integer arguments only.
    let rc = unsafe { libc::kill(libc::getpid(), libc::SIGINT) };
    assert!(rc == 0, "kill failed: {}", std::io::Error::last_os_error());
}

/// macOS has no call that leaves pages out of a core dump, and writes none by itself.
pub(crate) fn leaves_out(_: *mut std::ffi::c_void, _: usize, _: bool) {}
