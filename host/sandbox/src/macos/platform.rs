//! The macOS arms of crate::platform.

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

/// engine/obj_store.mjs's token for a system without /proc: `<pid>@pid`.
pub(crate) fn owner_token() -> String {
    format!("{}@pid", std::process::id())
}

/// utimensat(2) with a null time: both times now, on a file or a directory.
pub(crate) fn touch(path: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    // SAFETY: a NUL-terminated path; a null times pointer means now.
    let rc = unsafe { libc::utimensat(libc::AT_FDCWD, c.as_ptr(), std::ptr::null(), 0) };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

/// Unbuilt with the macOS backend (macos/mod.rs's residual), which starts no engine process to grant room to.
pub(crate) fn commit_room() -> u64 {
    panic!(
        "the macOS commit room is unbuilt with the macOS sandbox backend, which starts no engine process"
    );
}

extern "C" fn on_stop(_: libc::c_int) {
    crate::platform::STOP.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// SIGTERM and SIGINT set the stop request; the handler stores one atomic, which is async-signal-safe.
pub(crate) fn arm_stop_request() {
    for sig in [libc::SIGTERM, libc::SIGINT] {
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

/// statvfs(3): the blocks available to an unprivileged process, in bytes.
pub(crate) fn disk_room(path: &std::path::Path) -> u64 {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).expect("a path holds no NUL");
    // SAFETY: an all-zero statvfs is a valid value of the C struct, and statvfs writes only it.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a NUL-terminated path and a writable statvfs.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    assert!(
        rc == 0,
        "statvfs of {} failed: {}",
        path.display(),
        std::io::Error::last_os_error()
    );
    (st.f_bavail as u64).saturating_mul(st.f_frsize as u64)
}
